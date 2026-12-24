//! The quest log's hook for the running game (slice 5b part 3): what the field tick tells the tap. Each game tick the game gives `Hook::observe` what it looks like
//! from outside (the map, the cell, the way he faces, whether a step is under way, the keys), and the hook decides what that was in FireRed's terms: a scene begins
//! (standing at the start of the game or after a save, by warp after a map change), a step began (walk, run, bike) or a turn in place, a key was pressed. A map
//! change ends the scene (it is kept, with its map's name); a save cuts it (`cut`, called by the save) and the next tick begins a new one. Nothing here reads the game.
use crate::quest_log_book::QuestLogBook;
use crate::quest_log_record::{start_type_for, Facing, START_NORMAL, START_WARP};
use crate::quest_log_tap::{Dir, Start, Step, Tap, TickFacts};

/// The game's cell offsets as a direction: (0, 1) south, (0, -1) north, (-1, 0) west, (1, 0) east; none for any other.
pub fn dir_of(dx: i32, dz: i32) -> Option<Dir> {
    match (dx, dz) {
        (0, 1) => Some(Dir::South),
        (0, -1) => Some(Dir::North),
        (-1, 0) => Some(Dir::West),
        (1, 0) => Some(Dir::East),
        _ => None,
    }
}

/// What one game tick looked like from outside.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observed {
    pub map: String,
    pub x: i32,
    pub y: i32,
    pub facing: Option<Dir>,
    /// A step is under way (the avatar is moving between cells).
    pub moving: bool,
    pub held: Option<Dir>,
    pub run: bool,
    pub bike: bool,
    pub pressed_a: bool,
    /// A script or a text holds the field.
    pub locked: bool,
}

/// The tap and what the hook remembers between ticks.
#[derive(Clone, Debug, Default)]
pub struct Hook {
    tap: Tap,
    map: String,
    moving: bool,
    facing: Option<Dir>,
    warped: bool,
    seen: bool,
    /// FireRed's way: a scene begins at the first event told, never by itself (`Hook::tell`); the steps before it are not recorded.
    by_events: bool,
}

fn facing_of(d: Option<Dir>) -> Facing {
    match d {
        None => Facing::None,
        Some(Dir::South) => Facing::South,
        Some(Dir::North) => Facing::North,
        Some(Dir::West) => Facing::West,
        Some(Dir::East) => Facing::East,
    }
}

impl Hook {
    /// A hook whose scenes begin at the first event told (the game's).
    pub fn by_events() -> Hook {
        Hook { by_events: true, ..Hook::default() }
    }

    /// One game tick.
    pub fn observe(&mut self, book: &mut QuestLogBook, o: &Observed) {
        if self.seen && o.map != self.map {
            self.finish(book, false);
            self.warped = true;
        }
        if !self.tap.recording() && self.by_events {
            self.moving = o.moving;
            self.facing = o.facing;
            self.map = o.map.clone();
            self.seen = true;
            return;
        }
        if !self.tap.recording() {
            let start_type = if self.warped { START_WARP } else { START_NORMAL };
            self.tap.begin(facing_of(o.facing), Start { start_type, place: (0, 0, 0xFF, o.x as i16, o.y as i16) });
            self.warped = false;
            self.map = o.map.clone();
        }
        let began = o.moving && !self.moving;
        let step = match (o.facing, began) {
            (Some(d), true) if o.bike => Some(Step::Bike(d)),
            (Some(d), true) if o.run => Some(Step::Run(d)),
            (Some(d), true) => Some(Step::Walk(d)),
            (Some(d), false) if self.seen && !o.moving && self.facing != Some(d) => Some(Step::Turn(d)),
            _ => None,
        };
        let before = self.tap.kept();
        self.tap.tick(&TickFacts { pressed_a: o.pressed_a, pressed_b: false, held: o.held, step, locked: o.locked }, book);
        if self.tap.kept() != before {
            book.set_last_map(&self.map);
        }
        self.moving = o.moving;
        self.facing = o.facing;
        self.map = o.map.clone();
        self.seen = true;
    }

    /// An event the game tells the quest log (SetQuestLogEvent, after its gates: `quest_log_events::is_told`): a scene begins here if none records (a departure
    /// begins it by warp, any other event standing), and the event goes into it. Returns whether it was recorded.
    /// A scene is being recorded (FireRed's playback state is not stopped): what decides which gates an event passes.
    pub fn recording(&self) -> bool {
        self.tap.recording()
    }

    pub fn tell(&mut self, book: &mut QuestLogBook, id: u16, payload: &[u16], o: &Observed) -> bool {
        if !self.tap.recording() {
            self.tap.begin(facing_of(o.facing), Start { start_type: start_type_for(id), place: (0, 0, 0xFF, o.x as i16, o.y as i16) });
            self.map = o.map.clone();
            self.moving = o.moving;
            self.facing = o.facing;
            self.seen = true;
        }
        let before = self.tap.kept();
        let told = self.tap.tell(id, payload, book);
        if self.tap.kept() != before {
            book.set_last_map(&self.map);
        }
        told
    }

    /// The game is saved mid-scene (QuestLog_CutRecording): what was recorded so far is kept and the next tick begins a new scene standing.
    pub fn cut(&mut self, book: &mut QuestLogBook) {
        self.finish(book, true);
    }

    fn finish(&mut self, book: &mut QuestLogBook, cut: bool) {
        let before = self.tap.kept();
        if cut {
            self.tap.cut(book);
        } else {
            self.tap.end(book);
        }
        if self.tap.kept() != before {
            book.set_last_map(&self.map);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_log::ACTION_MOVEMENT;
    use crate::quest_log_play::read_script;

    fn at(map: &str, x: i32, moving: bool) -> Observed {
        Observed { map: map.into(), x, y: 8, facing: Some(Dir::East), moving, ..Default::default() }
    }

    fn moves(book: &QuestLogBook, n: usize) -> Vec<u8> {
        let l = read_script(&book.playback()[n].script);
        l.actions[..l.action_count].iter().filter(|a| a.kind == ACTION_MOVEMENT).map(|a| a.data[3]).collect()
    }

    #[test]
    fn the_cell_offsets_are_the_four_directions() {
        assert_eq!((dir_of(0, 1), dir_of(0, -1), dir_of(-1, 0), dir_of(1, 0), dir_of(1, 1)), (Some(Dir::South), Some(Dir::North), Some(Dir::West), Some(Dir::East), None));
    }

    #[test]
    fn the_first_tick_begins_a_scene_standing_and_a_save_keeps_it_with_its_map() {
        let (mut h, mut book) = (Hook::default(), QuestLogBook::default());
        h.observe(&mut book, &at("pallet", 6, false));
        assert!(book.is_unused(), "nothing is kept until the scene ends");
        h.cut(&mut book);
        assert_eq!(book.count(), 1);
        assert_eq!((book.playback()[0].start_type, book.maps()), (1, vec!["pallet".to_string()]));
        h.observe(&mut book, &at("pallet", 6, false));
        h.cut(&mut book);
        assert_eq!(book.count(), 2, "after a save the next tick begins another scene");
    }

    #[test]
    fn a_step_began_is_a_walk_run_or_bike_step_and_a_turn_in_place_is_a_turn() {
        let (mut h, mut book) = (Hook::default(), QuestLogBook::default());
        h.observe(&mut book, &at("pallet", 6, false));
        h.observe(&mut book, &at("pallet", 6, true));
        h.observe(&mut book, &at("pallet", 6, true));
        h.observe(&mut book, &at("pallet", 7, false));
        h.observe(&mut book, &Observed { run: true, ..at("pallet", 7, true) });
        h.observe(&mut book, &Observed { facing: Some(Dir::North), ..at("pallet", 8, false) });
        h.cut(&mut book);
        let m = moves(&book, 0);
        assert!(m.contains(&0x13), "a walk east: {m:?}");
        assert!(m.contains(&0x40), "a run east: {m:?}");
        assert!(m.contains(&1), "a turn north: {m:?}");
        assert_eq!(m.iter().filter(|&&x| x == 0x13).count(), 1, "a step is one action however many ticks it takes");
    }

    #[test]
    fn a_map_change_keeps_the_scene_on_the_old_map_and_begins_a_warp_scene_on_the_new() {
        let (mut h, mut book) = (Hook::default(), QuestLogBook::default());
        h.observe(&mut book, &at("pallet", 6, false));
        h.observe(&mut book, &at("pallet_house", 2, false));
        assert_eq!(book.maps(), ["pallet".to_string()]);
        h.cut(&mut book);
        assert_eq!(book.count(), 2);
        assert_eq!((book.playback()[1].start_type, book.maps()[1].as_str()), (2, "pallet_house"));
    }

    #[test]
    fn a_hook_of_the_games_kind_begins_no_scene_by_itself() {
        let (mut h, mut book) = (Hook::by_events(), QuestLogBook::default());
        h.observe(&mut book, &at("pallet", 6, false));
        h.observe(&mut book, &at("pallet", 7, true));
        h.cut(&mut book);
        assert!(book.is_unused(), "nothing was told, nothing is kept");
    }

    #[test]
    fn the_first_event_told_begins_a_scene_where_the_player_stands_and_a_departure_begins_it_by_warp() {
        let (mut h, mut book) = (Hook::by_events(), QuestLogBook::default());
        h.observe(&mut book, &at("pallet", 6, false));
        assert!(h.tell(&mut book, crate::quest_log::ev::USED_ITEM, &[1, 0xFFFF, 0xFFFF], &at("pallet", 6, false)));
        h.observe(&mut book, &at("pallet", 6, true));
        h.observe(&mut book, &at("pallet", 7, false));
        h.cut(&mut book);
        assert_eq!(book.count(), 1);
        let s = &book.playback()[0];
        assert_eq!((s.start_type, s.x, s.y, book.maps()[0].as_str()), (1, 6, 8, "pallet"));
        assert!(moves(&book, 0).contains(&0x13), "the steps after the event are recorded");
        let mut h2 = Hook::by_events();
        let mut book2 = QuestLogBook::default();
        assert!(h2.tell(&mut book2, crate::quest_log::ev::DEPARTED, &[0x0502], &at("viridian_city", 3, false)));
        h2.cut(&mut book2);
        assert_eq!(book2.playback()[0].start_type, 2, "a departure begins a scene by warp");
    }

    #[test]
    fn an_event_told_while_a_scene_records_goes_into_it() {
        let (mut h, mut book) = (Hook::by_events(), QuestLogBook::default());
        let o = at("pallet", 6, false);
        assert!(h.tell(&mut book, crate::quest_log::ev::USED_ITEM, &[1, 0xFFFF, 0xFFFF], &o));
        assert!(h.tell(&mut book, crate::quest_log::ev::BOUGHT_ITEM, &[1, 1, 0, 100, 0x101], &o));
        h.cut(&mut book);
        assert_eq!(book.count(), 1, "two events, one scene");
        let s = &book.playback()[0].script;
        assert_eq!(read_script(s).events.len(), 2);
    }

    #[test]
    fn a_locked_field_records_no_step() {
        let (mut h, mut book) = (Hook::default(), QuestLogBook::default());
        h.observe(&mut book, &at("pallet", 6, false));
        h.observe(&mut book, &Observed { locked: true, ..at("pallet", 6, true) });
        h.cut(&mut book);
        assert!(!moves(&book, 0).contains(&0x13));
    }
}
