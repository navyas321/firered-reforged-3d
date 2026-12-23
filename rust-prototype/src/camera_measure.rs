//! 2.0.0, headline 3 (design section 11): what the camera's measuring run counts. For every place a battle can start, the far end the idle
//! arc would take there (the game's own `arc_room_of`), single and double, summed by the kind of place; and of a played battle, with
//! FR3D_CAMERA_LOG set, one line for each part (a stretch of waiting, or a move) when it ends.
use crate::battle_camera::{ARC_FAR_DOUBLE, ARC_FAR_SINGLE, ARC_LEAST, ARC_STEP};
use crate::{Cell, Map};
use std::collections::BTreeMap;

/// A swing that ends at or under this is a short one (design section 11: 6 to 20 degrees).
pub const SHORT_TO: f32 = 20.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swing {
    /// Under `ARC_LEAST` degrees free: the camera only breathes.
    None,
    Short,
    /// Over `SHORT_TO` and stopped before the whole range.
    Part,
    Full,
}

pub fn swing(far: f32, double: bool) -> Swing {
    let range = if double { ARC_FAR_DOUBLE } else { ARC_FAR_SINGLE };
    if far < ARC_LEAST {
        Swing::None
    } else if far >= range - 1e-3 {
        Swing::Full
    } else if far <= SHORT_TO {
        Swing::Short
    } else {
        Swing::Part
    }
}

pub fn kind_of(map: &Map) -> &'static str {
    match map.map_type.as_str() {
        "MAP_TYPE_UNDERGROUND" => "cave",
        "MAP_TYPE_ROUTE" | "MAP_TYPE_OCEAN_ROUTE" | "MAP_TYPE_UNDERWATER" => "route",
        "MAP_TYPE_TOWN" | "MAP_TYPE_CITY" => "town",
        _ if map.indoor => "room",
        _ => "route",
    }
}

/// The places of a map a battle can start at: every cell with wild Pokemon (tall grass, a cave's floor, water) and every cell of `trainers`
/// (where the trainers and the fixed battles of the map stand).
pub fn battle_cells(map: &Map, trainers: &[Cell]) -> Vec<Cell> {
    (0..map.height() as i32)
        .flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y)))
        .filter(|c| map.encounter_type(*c) != 0 || trainers.contains(c))
        .collect()
}

/// The counts: by kind of place and single or double, how many places have each swing.
#[derive(Default, Debug, PartialEq)]
pub struct Count(pub BTreeMap<(&'static str, bool), [u32; 4]>);

impl Count {
    pub fn add(&mut self, kind: &'static str, double: bool, far: f32) {
        self.0.entry((kind, double)).or_default()[swing(far, double) as usize] += 1;
    }

    /// One line a kind: the share of its places with a full swing, a part, a short one and none.
    pub fn table(&self) -> String {
        let mut out = String::from("place\tbattle\tplaces\tfull %\tpart %\tshort %\tnone %\n");
        for ((kind, double), n) in &self.0 {
            let all: u32 = n.iter().sum();
            let share = |s: Swing| f64::from(n[s as usize]) * 100. / f64::from(all);
            out += &format!("{kind}\t{}\t{all}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\n", if *double { "double" } else { "single" }, share(Swing::Full), share(Swing::Part), share(Swing::Short), share(Swing::None));
        }
        out
    }
}

/// The camera counts as turning while it goes at least this fast, degrees a second (the arc's ends, where it turns round, are slower).
pub const TURNING: f32 = 0.25;

/// What one part of a played battle (the waiting, or one move) was seen to do.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Seen {
    pub secs: f32,
    /// Degrees turned along the arc, both ways added.
    pub degrees: f32,
    /// Seconds it turned slower than `TURNING`.
    pub still: f32,
}

/// A played battle's count, a frame at a time: by part, None while the game waits for the player, else the move playing.
#[derive(Default, Debug)]
pub struct Played {
    pub parts: BTreeMap<Option<String>, Seen>,
    last: Option<f32>,
}

impl Played {
    /// One frame of `dt` seconds with the arc at `degrees`.
    pub fn frame(&mut self, dt: f32, degrees: f32, part: Option<&str>) {
        let turned = self.last.map_or(0., |l| (degrees - l).abs());
        self.last = Some(degrees);
        let seen = self.parts.entry(part.map(str::to_owned)).or_default();
        seen.secs += dt;
        seen.degrees += turned;
        if turned < TURNING * dt {
            seen.still += dt;
        }
    }

    /// The figure that answers for "the battle camera": of the time the game waited for the player, the share the camera was turning.
    pub fn turning_share(&self) -> Option<f32> {
        self.parts.get(&None).filter(|s| s.secs > 0.).map(|s| 1. - s.still / s.secs)
    }
}

/// What ended the arc short of the whole range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The whole range is free.
    Nothing,
    /// The ground: scenery under the camera or on the way to the stage (`arc_room_of`).
    Ground,
    /// A battler or a person covered at some place of the arc.
    Covered,
    /// The eye would move faster than it may.
    Speed,
}

/// `near` + `far` is where the arc ends; `room` how far the ground allows from home; `before_speed` the arc before the eye's speed cut it.
pub fn stopped_by(near: f32, far: f32, range: f32, room: f32, before_speed: f32) -> Stop {
    if near + far >= range - 1e-3 {
        Stop::Nothing
    } else if far < before_speed {
        Stop::Speed
    } else if near + far + ARC_STEP > room + 1e-3 {
        Stop::Ground
    } else {
        Stop::Covered
    }
}

/// FR3D_CAMERA_LOG (a measuring run only): nothing of this runs without it, and nothing a player sees changes with it.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("FR3D_CAMERA_LOG").is_some())
}

/// The part a frame belongs to: the move whose look plays; else the waiting (`Some(None)`) while the game waits for the player; else
/// no part (messages, entrances) and the frame is not counted.
pub fn part_of(look: Option<&str>, waits: bool) -> Option<Option<&str>> {
    look.map(Some).or(waits.then_some(None))
}

/// A played battle, told a frame at a time; a part's count comes back when the part ends.
#[derive(Default)]
pub struct Log {
    /// The battle's map, cell and kind of place.
    pub place: String,
    part: Option<Option<String>>,
    seen: Played,
}

impl Log {
    pub fn frame(&mut self, dt: f32, degrees: f32, part: Option<Option<&str>>) -> Option<(Option<String>, Seen)> {
        let same = self.part.as_ref().map(|p| p.as_deref()) == part;
        let ended = if same { None } else { self.end() };
        if let Some(part) = part {
            self.seen.frame(dt, degrees, part);
            self.part = Some(part.map(str::to_owned));
        }
        ended
    }

    /// The part in hand is over (the battle ended, or another part began).
    pub fn end(&mut self) -> Option<(Option<String>, Seen)> {
        let part = self.part.take()?;
        let seen = self.seen.parts.remove(&part)?;
        self.seen.last = None;
        Some((part, seen))
    }
}

/// The log's one line for a part of a battle whose arc starts at `near`, goes `far` and was ended by `cause`.
pub fn line(place: &str, double: bool, near: f32, far: f32, cause: Stop, part: &Option<String>, seen: Seen) -> String {
    let battle = if double { "double" } else { "single" };
    let part = part.as_deref().unwrap_or("waiting");
    let turning = if seen.secs > 0. { 100. * (1. - seen.still / seen.secs) } else { 0. };
    format!("battle camera: {place} {battle} near {near:.0} far {far:.0} cause {cause:?} part {part} secs {:.1} degrees {:.1} still {:.1} turning {turning:.0}%", seen.secs, seen.degrees, seen.still)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swing_is_none_short_part_or_full() {
        assert_eq!([0., 4., 6., 20., 22., 36.].map(|d| swing(d, false)), [Swing::None, Swing::None, Swing::Short, Swing::Short, Swing::Part, Swing::Full]);
        assert_eq!([0., 6., 14., 16.].map(|d| swing(d, true)), [Swing::None, Swing::Short, Swing::Short, Swing::Full], "a double battle's range is 16");
    }

    #[test]
    fn a_battle_starts_on_wild_ground_and_at_a_trainer() {
        let map = Map::test_grid(4, 2, |c| c.0 == 1);
        assert_eq!(battle_cells(&map, &[]), [Cell(1, 0), Cell(1, 1)]);
        assert_eq!(battle_cells(&map, &[Cell(3, 0), Cell(1, 1)]), [Cell(1, 0), Cell(3, 0), Cell(1, 1)], "each cell once");
    }

    #[test]
    fn the_table_counts_by_kind_and_by_battle() {
        let mut count = Count::default();
        for far in [36., 36., 0., 12.] {
            count.add("route", false, far);
        }
        count.add("cave", true, 16.);
        assert_eq!(count.table(), "place\tbattle\tplaces\tfull %\tpart %\tshort %\tnone %\ncave\tdouble\t1\t100\t0\t0\t0\nroute\tsingle\t4\t50\t0\t25\t25\n");
        let mut room = Map::test_grid(1, 1, |_| false);
        assert_eq!(kind_of(&room), "route", "a world with no map types");
        room.indoor = true;
        assert_eq!(kind_of(&room), "room");
        room.map_type = "MAP_TYPE_UNDERGROUND".into();
        assert_eq!(kind_of(&room), "cave");
    }

    /// A made-up battle: two seconds of waiting with the arc going 1.5 degrees a second, one still, then a move that turns it fast.
    #[test]
    fn a_made_up_battle_is_counted() {
        let mut battle = Played::default();
        for f in 0..=8 {
            battle.frame(0.25, f as f32 * 0.375, None);
        }
        for _ in 0..4 {
            battle.frame(0.25, 3., None);
        }
        for f in 1..=4 {
            battle.frame(0.25, 3. + f as f32 * 1.5, Some("WATER_GUN"));
        }
        let waiting = battle.parts[&None];
        assert_eq!((waiting.secs, waiting.degrees, waiting.still), (3.25, 3., 1.25), "the first frame and the four still ones");
        assert_eq!(battle.parts[&Some("WATER_GUN".into())], Seen { secs: 1., degrees: 6., still: 0. });
        assert!((battle.turning_share().unwrap() - 8. / 13.).abs() < 1e-6);
        assert_eq!(Played::default().turning_share(), None);
    }

    #[test]
    fn the_arc_s_end_is_laid_to_one_cause() {
        assert_eq!(stopped_by(0., 36., 36., f32::MAX, 36.), Stop::Nothing);
        assert_eq!(stopped_by(4., 32., 36., f32::MAX, 32.), Stop::Nothing, "it starts past home");
        assert_eq!(stopped_by(0., 12., 36., 12., 12.), Stop::Ground);
        assert_eq!(stopped_by(0., 12., 36., f32::MAX, 12.), Stop::Covered);
        assert_eq!(stopped_by(0., 8., 36., f32::MAX, 14.), Stop::Speed);
    }

    #[test]
    fn a_part_is_the_move_that_plays_or_the_waiting_or_none() {
        assert_eq!(part_of(Some("POUND"), true), Some(Some("POUND")));
        assert_eq!(part_of(None, true), Some(None));
        assert_eq!(part_of(None, false), None);
    }

    #[test]
    fn each_part_of_a_made_up_battle_is_said_once_when_it_ends() {
        let mut log = Log::default();
        assert_eq!(log.frame(0.5, 0., Some(None)), None);
        assert_eq!(log.frame(0.5, 1., Some(None)), None);
        // A move begins: the waiting before it is said.
        let (part, seen) = log.frame(0.5, 4., Some(Some("POUND"))).unwrap();
        assert_eq!((part, seen.secs, seen.degrees, seen.still), (None, 1., 1., 0.5));
        // A message: the move is said, and nothing is counted until the next part.
        let (part, seen) = log.frame(0.5, 9., None).unwrap();
        assert_eq!((part.as_deref(), seen.secs), (Some("POUND"), 0.5));
        assert_eq!(log.frame(0.5, 9., None), None);
        assert_eq!(log.frame(0.5, 20., Some(None)), None);
        let (_, seen) = log.end().unwrap();
        assert_eq!((seen.secs, seen.degrees), (0.5, 0.), "what turned while nothing was counted is not the next part's");
        assert_eq!(log.end(), None);
        assert_eq!(line("map m cell (1,2) route", false, 0., 12., Stop::Ground, &None, Seen { secs: 4., degrees: 6., still: 1. }),
            "battle camera: map m cell (1,2) route single near 0 far 12 cause Ground part waiting secs 4.0 degrees 6.0 still 1.0 turning 75%");
    }
}
