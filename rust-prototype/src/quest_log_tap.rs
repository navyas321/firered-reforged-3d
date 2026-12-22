//! The quest log's recording tap (slice 5b, part 2): what the running game tells the recorder each tick. The game (the field) fills a `TickFacts` from what happened
//! this tick (the keys, a step begun, whether the field is locked) and calls `Tap::tick`; the tap turns them into FireRed's field input word and movement actions
//! (overworld.c 1408 QL_RecordFieldInput; field_player_avatar.c PlayerSetAnimId's QuestLogRecordPlayerStep) and hands them to the recorder. A scene begins with `begin`
//! and ends with `end` (an event ends it) or `cut` (the game is saved mid-scene), which keep the scene in the save's book. Nothing here reads the game itself.
use crate::quest_log::{self as ql, update_repeat, Script, Tracker};
use crate::quest_log_book::QuestLogBook;
use crate::quest_log_record::{Facing, Recorder, FACE_DOWN};

/// The player's direction in the dpad byte of the field input and in a movement's way (constants/global.h DIR_*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    South,
    North,
    West,
    East,
}

impl Dir {
    /// DIR_SOUTH 1, DIR_NORTH 2, DIR_WEST 3, DIR_EAST 4 (the byte `FieldInput::dpadDirection` holds).
    pub fn dpad(self) -> u8 {
        match self {
            Dir::South => 1,
            Dir::North => 2,
            Dir::West => 3,
            Dir::East => 4,
        }
    }

    /// 0 down, 1 up, 2 left, 3 right: the offset FireRed's movement ids come in.
    fn offset(self) -> u8 {
        match self {
            Dir::South => 0,
            Dir::North => 1,
            Dir::West => 2,
            Dir::East => 3,
        }
    }
}

/// What the player's avatar began this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Turned to face a way without moving (MOVEMENT_ACTION_FACE_*).
    Turn(Dir),
    /// A step on foot (WALK_NORMAL_*).
    Walk(Dir),
    /// A step run with the shoes (PLAYER_RUN_*).
    Run(Dir),
    /// A step on the bike (WALK_FASTER_*).
    Bike(Dir),
}

impl Step {
    /// The movement action id (constants/event_object_movement.h).
    pub fn movement(self) -> u8 {
        match self {
            Step::Turn(d) => d.offset(),
            Step::Walk(d) => 0x10 + d.offset(),
            Step::Run(d) => 0x3D + d.offset(),
            Step::Bike(d) => 0x35 + d.offset(),
        }
    }
}

/// One tick of the field, as the recorder needs it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TickFacts {
    pub pressed_a: bool,
    pub pressed_b: bool,
    /// A direction key is held (FieldInput heldDirection and heldDirection2).
    pub held: Option<Dir>,
    /// The step the avatar began this tick (None: none).
    pub step: Option<Step>,
    /// The field is locked (a script, a text, a menu): nothing of this tick is recorded as movement, and the input waits one tick.
    pub locked: bool,
}

/// FieldInput as a word (`& 0x00FF00F3` is what a recording keeps): bit 0 A, 4 and 5 a direction held, 6 took a step, 7 B, bits 16 to 23 the dpad direction.
pub fn field_input(f: &TickFacts) -> u32 {
    let mut word = 0u32;
    if f.pressed_a {
        word |= 1;
    }
    if let Some(d) = f.held {
        word |= (1 << 4) | (1 << 5);
        word |= u32::from(d.dpad()) << 16;
    }
    if f.step.is_some_and(|s| !matches!(s, Step::Turn(_))) {
        word |= 1 << 6;
    }
    if f.pressed_b {
        word |= 1 << 7;
    }
    word
}

/// Where a scene began, as the save keeps it (map group, map number, warp id, x, y) with its start type (1 standing, 2 by warp).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub start_type: u8,
    pub place: (u8, u8, u8, i16, i16),
}

/// The tap: one scene's recording while it runs.
#[derive(Clone, Debug, Default)]
pub struct Tap {
    recorder: Option<Recorder>,
    start: Option<Start>,
    /// Scenes finished so far in this run of the game (the recorder's slot number).
    scene_num: usize,
    /// Scenes put in the book so far (a hook compares it before and after a call to know one was kept).
    kept: u32,
    /// quest_log_events.c gQuestLogRepeatEventTracker: the same event again on the same action is a repeat in one record.
    tracker: Tracker,
    /// gQuestLogDefeatedWildMonRecord: where the open wild-battle record starts in the script (its header word), rewritten in place by the next wild battle.
    wild_at: Option<usize>,
    /// sStepRecordingMode == DISABLED_UNTIL_DEPART: an escape rope was used and the next departure is swallowed.
    until_depart: bool,
}

impl Tap {
    /// A scene begins (QL_StartRecordingAction): the player faces `facing`, the scene began as `start`.
    pub fn begin(&mut self, facing: Facing, start: Start) {
        self.recorder = Some(Recorder::start(facing, self.scene_num % ql::SCENE_COUNT));
        self.start = Some(start);
        self.tracker = Tracker::default();
        self.wild_at = None;
    }

    pub fn recording(&self) -> bool {
        self.recorder.as_ref().is_some_and(|r| r.recording)
    }

    /// One tick of the field: the step, then the field input, then the recorder's own tick; a script that fills up ends its scene by itself.
    pub fn tick(&mut self, f: &TickFacts, book: &mut QuestLogBook) {
        let Some(rec) = self.recorder.as_mut().filter(|r| r.recording) else { return };
        if let Some(step) = f.step {
            rec.record_player_step(step.movement(), f.locked);
        }
        rec.record_field_input(field_input(f), f.locked);
        // QL_TryRunActions in the recording state, once a tick: an unlocked tick adds one to the next action's wait, and a full buffer stops the recording.
        rec.count_tick(f.locked);
        rec.tick();
        if !rec.recording {
            self.keep(book);
        }
    }

    /// An event ends the scene (QL_FinishRecordingScene): it is kept.
    pub fn end(&mut self, book: &mut QuestLogBook) {
        if let Some(rec) = self.recorder.as_mut() {
            rec.finish();
        }
        self.keep(book);
    }

    /// SetQuestLogEvent's recording (after the game's own gates): the event goes into the scene's script at the action it happened on. A wild battle while a wild
    /// record is open rewrites that record's words in place; any other event closes it. The same event on the same action is a repeat of the one record. A record that
    /// does not fit ends the scene (QL_FinishRecordingScene); any trainer's win (gym leader, Elite Four, Champion, ordinary), whose battle turns step recording off, does too. Returns whether it was
    /// recorded; false when no scene records.
    pub fn tell(&mut self, id: u16, payload: &[u16], book: &mut QuestLogBook) -> bool {
        if id == ql::ev::DEPARTED && self.until_depart {
            self.until_depart = false;
            return false;
        }
        if id != ql::ev::DEPARTED {
            self.until_depart = false;
        }
        let Some(rec) = self.recorder.as_mut().filter(|r| r.recording) else { return false };
        if id == ql::ev::DEFEATED_WILD_MON {
            if let Some(at) = self.wild_at {
                for (i, w) in payload.iter().enumerate() {
                    rec.script.words[at + 2 + i] = *w;
                }
                return true;
            }
        } else {
            self.wild_at = None;
        }
        let idx = rec.cur as u16;
        update_repeat(&mut self.tracker, id, idx);
        let at = rec.script.cursor;
        if !rec.script.record_event(&self.tracker, id, idx, payload) {
            self.end(book);
            return false;
        }
        if id == ql::ev::DEFEATED_WILD_MON {
            self.wild_at = Some(at);
        }
        let rope = id == ql::ev::USED_ITEM && payload.first() == Some(&85);
        if rope {
            self.until_depart = true;
        }
        let safari = id == ql::ev::DEPARTED && payload.first().is_some_and(|w| w >> 8 == 36);
        if rope || safari || matches!(id, ql::ev::DEFEATED_GYM_LEADER | ql::ev::DEFEATED_E4_MEMBER | ql::ev::DEFEATED_CHAMPION | ql::ev::DEFEATED_TRAINER) {
            self.end(book);
        }
        true
    }

    /// The game is saved mid-scene (QuestLog_CutRecording): what was recorded so far is kept, ended with a wait.
    pub fn cut(&mut self, book: &mut QuestLogBook) {
        if let Some(rec) = self.recorder.as_mut() {
            rec.cut();
        }
        self.keep(book);
    }

    fn keep(&mut self, book: &mut QuestLogBook) {
        if let (Some(rec), Some(start)) = (self.recorder.take(), self.start.take()) {
            if rec.script.cursor > 0 {
                book.keep_recording(&rec, start.start_type, start.place);
                self.kept += 1;
            }
            self.scene_num += 1;
        }
    }

    /// How many scenes this tap has put in the book.
    pub fn kept(&self) -> u32 {
        self.kept
    }

    /// The script written so far (for a test or a look): empty when nothing records.
    pub fn script(&self) -> Script {
        self.recorder.as_ref().map(|r| r.script.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_log_play::read_script;

    const START: Start = Start { start_type: 1, place: (3, 0, 0xFF, 6, 8) };

    fn movements(book: &QuestLogBook) -> Vec<u8> {
        let loaded = read_script(&book.playback()[0].script);
        loaded.actions[..loaded.action_count].iter().filter(|a| a.kind == ql::ACTION_MOVEMENT).map(|a| a.data[3]).collect()
    }

    #[test]
    fn the_movement_ids_are_firereds() {
        assert_eq!(Step::Walk(Dir::South).movement(), 0x10);
        assert_eq!(Step::Walk(Dir::East).movement(), 0x13);
        assert_eq!(Step::Run(Dir::North).movement(), 0x3E);
        assert_eq!(Step::Bike(Dir::West).movement(), 0x37);
        assert_eq!(Step::Turn(Dir::West).movement(), 2);
    }

    #[test]
    fn the_field_input_word_keeps_a_b_the_direction_and_a_step() {
        assert_eq!(field_input(&TickFacts::default()), 0);
        assert_eq!(field_input(&TickFacts { pressed_a: true, ..Default::default() }), 1);
        let walk = TickFacts { held: Some(Dir::North), step: Some(Step::Walk(Dir::North)), ..Default::default() };
        assert_eq!(field_input(&walk), (2 << 16) | (1 << 4) | (1 << 5) | (1 << 6));
        let turn = TickFacts { held: Some(Dir::West), step: Some(Step::Turn(Dir::West)), ..Default::default() };
        assert_eq!(field_input(&turn) & (1 << 6), 0, "a turn in place is no step");
        assert_eq!(field_input(&TickFacts { pressed_b: true, ..Default::default() }), 1 << 7);
    }

    #[test]
    fn a_scene_records_the_steps_and_is_kept_when_an_event_ends_it() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        tap.tick(&TickFacts::default(), &mut book);
        assert!(!tap.recording(), "nothing records before a scene begins");
        tap.begin(Facing::South, START);
        assert!(tap.recording());
        for _ in 0..16 {
            tap.tick(&TickFacts { held: Some(Dir::South), step: None, ..Default::default() }, &mut book);
        }
        tap.tick(&TickFacts { held: Some(Dir::East), step: Some(Step::Walk(Dir::East)), ..Default::default() }, &mut book);
        tap.end(&mut book);
        assert!(!tap.recording());
        assert_eq!(book.count(), 1);
        let kept = &book.playback()[0];
        assert_eq!((kept.start_type, kept.map_group, kept.x, kept.y), (1, 3, 6, 8));
        let moves = movements(&book);
        assert_eq!(moves[0], FACE_DOWN, "the scene begins facing the way he stood");
        assert!(moves.contains(&0x13), "{moves:?}");
    }

    #[test]
    fn a_locked_field_records_no_step() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        tap.begin(Facing::North, START);
        tap.tick(&TickFacts { step: Some(Step::Walk(Dir::West)), locked: true, ..Default::default() }, &mut book);
        tap.end(&mut book);
        assert!(!movements(&book).contains(&0x12));
    }

    #[test]
    fn saving_mid_scene_keeps_what_was_recorded_and_the_next_scene_has_the_next_slot() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        tap.begin(Facing::West, START);
        tap.tick(&TickFacts { step: Some(Step::Walk(Dir::West)), ..Default::default() }, &mut book);
        tap.cut(&mut book);
        assert_eq!(book.count(), 1);
        assert!(!tap.recording());
        tap.begin(Facing::West, Start { start_type: 2, place: (1, 1, 0, 2, 2) });
        tap.end(&mut book);
        assert_eq!(book.count(), 2);
        assert_eq!(book.playback()[1].start_type, 2);
    }

    #[test]
    fn an_event_is_recorded_at_its_action_and_the_gym_leaders_ends_the_scene() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        assert!(!tap.tell(ql::ev::USED_ITEM, &[1, 0xFFFF, 0xFFFF], &mut book), "nothing records, nothing is told");
        tap.begin(Facing::South, START);
        tap.tick(&TickFacts { step: Some(Step::Walk(Dir::South)), ..Default::default() }, &mut book);
        assert!(tap.tell(ql::ev::USED_ITEM, &[1, 0xFFFF, 0xFFFF], &mut book));
        assert!(tap.recording(), "an item does not end the scene");
        assert!(tap.tell(ql::ev::DEFEATED_GYM_LEADER, &[3, 2, 0, 1], &mut book));
        assert!(!tap.recording(), "a gym leader's battle does");
        assert_eq!(book.count(), 1);
        let ids: Vec<u16> = {
            let s = &book.playback()[0].script;
            let l = read_script(s);
            l.events.iter().map(|&at| s.words[at] & 0x0FFF).collect()
        };
        assert_eq!(ids, [ql::ev::USED_ITEM, ql::ev::DEFEATED_GYM_LEADER]);
    }

    #[test]
    fn every_told_trainers_win_ends_a_scene() {
        for (id, ends) in [(ql::ev::DEFEATED_GYM_LEADER, true), (ql::ev::DEFEATED_E4_MEMBER, true), (ql::ev::DEFEATED_CHAMPION, true), (ql::ev::DEFEATED_TRAINER, true)] {
            let mut tap = Tap::default();
            let mut book = QuestLogBook::default();
            tap.begin(Facing::South, START);
            tap.tick(&TickFacts { step: Some(Step::Walk(Dir::South)), ..Default::default() }, &mut book);
            let words = vec![1u16; (ql::cmd_size(id).unwrap() - 4) / 2];
            assert!(tap.tell(id, &words, &mut book), "event {id} is recorded");
            assert_eq!(!tap.recording(), ends, "event {id}: a scene ends on it for every kind of trainer win: each turns step recording off");
            assert_eq!(book.count(), u8::from(ends));
        }
    }

    #[test]
    fn the_escape_rope_ends_a_scene_and_swallows_the_next_departure_and_the_safari_zone_ends_one() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        tap.begin(Facing::South, START);
        tap.tick(&TickFacts { step: Some(Step::Walk(Dir::South)), ..Default::default() }, &mut book);
        assert!(tap.tell(ql::ev::USED_ITEM, &[85, 0xFFFF, 0x59], &mut book));
        assert!(!tap.recording(), "an escape rope turns step recording off until the next departure");
        assert_eq!(book.count(), 1);
        tap.begin(Facing::South, START);
        assert!(!tap.tell(ql::ev::DEPARTED, &[0x0959], &mut book), "that departure is swallowed");
        assert!(tap.recording());
        assert!(tap.tell(ql::ev::DEPARTED, &[0x0959], &mut book), "and only that one");
        assert!(tap.recording(), "an ordinary departure does not end a scene");
        assert!(tap.tell(ql::ev::DEPARTED, &[0x2459], &mut book));
        assert!(!tap.recording(), "the Safari Zone's does");
        tap.begin(Facing::South, START);
        assert!(tap.tell(ql::ev::USED_ITEM, &[85, 0xFFFF, 0x59], &mut book));
        tap.begin(Facing::South, START);
        assert!(tap.tell(ql::ev::USED_ITEM, &[86, 0xFFFF, 0xFFFF], &mut book), "any other event clears the swallowing");
        assert!(tap.tell(ql::ev::DEPARTED, &[0x0959], &mut book));
    }

    #[test]
    fn two_wild_battles_are_one_record_rewritten_in_place_and_another_event_closes_it() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        tap.begin(Facing::South, START);
        assert!(tap.tell(ql::ev::DEFEATED_WILD_MON, &[4, 0, 1, 2], &mut book));
        let first = tap.script().cursor;
        assert!(tap.tell(ql::ev::DEFEATED_WILD_MON, &[4, 0, 2, 2], &mut book));
        assert_eq!(tap.script().cursor, first, "the second battle added nothing");
        assert_eq!(tap.script().words[first - 2], 2, "it rewrote the counts of the first");
        assert!(tap.tell(ql::ev::USED_ITEM, &[1, 0xFFFF, 0xFFFF], &mut book));
        assert!(tap.tell(ql::ev::DEFEATED_WILD_MON, &[4, 0, 1, 2], &mut book));
        assert!(tap.script().cursor > first, "after another event a wild battle is a new record");
    }

    #[test]
    fn the_same_event_twice_on_one_action_is_one_record_with_a_repeat() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        tap.begin(Facing::South, START);
        let before = tap.script().cursor;
        assert!(tap.tell(ql::ev::GAVE_HELD_ITEM, &[1, 2], &mut book));
        let one = tap.script().cursor;
        assert!(tap.tell(ql::ev::GAVE_HELD_ITEM, &[3, 2], &mut book));
        assert_eq!(tap.script().cursor - one, 2, "the repeat adds its payload alone, no second header");
        assert_eq!(one - before, 4);
    }

    #[test]
    fn an_event_that_does_not_fit_ends_the_scene() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        tap.begin(Facing::South, START);
        let mut told = 0;
        while tap.recording() && told < 200 {
            tap.tick(&TickFacts { step: Some(Step::Walk(Dir::South)), held: Some(Dir::South), ..Default::default() }, &mut book);
            if tap.tell(ql::ev::BOUGHT_ITEM, &[1, 1, 0, 100, 0x101], &mut book) {
                told += 1;
            }
        }
        assert!(!tap.recording() && book.count() == 1, "the full script ended the scene after {told} events");
    }

    #[test]
    fn a_script_that_fills_up_ends_its_scene_by_itself() {
        let mut tap = Tap::default();
        let mut book = QuestLogBook::default();
        tap.begin(Facing::South, START);
        let mut n = 0;
        while tap.recording() && n < 5000 {
            n += 1;
            let dir = if n % 2 == 0 { Dir::East } else { Dir::West };
            tap.tick(&TickFacts { pressed_a: n % 3 == 0, held: Some(dir), step: Some(Step::Walk(dir)), ..Default::default() }, &mut book);
        }
        assert!(!tap.recording(), "the 128-word script is full after {n} ticks");
        assert_eq!(book.count(), 1);
    }
}
