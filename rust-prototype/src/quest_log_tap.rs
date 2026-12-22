//! The quest log's recording tap (slice 5b, part 2): what the running game tells the recorder each tick. The game (the field) fills a `TickFacts` from what happened
//! this tick (the keys, a step begun, whether the field is locked) and calls `Tap::tick`; the tap turns them into FireRed's field input word and movement actions
//! (overworld.c 1408 QL_RecordFieldInput; field_player_avatar.c PlayerSetAnimId's QuestLogRecordPlayerStep) and hands them to the recorder. A scene begins with `begin`
//! and ends with `end` (an event ends it) or `cut` (the game is saved mid-scene), which keep the scene in the save's book. Nothing here reads the game itself.
use crate::quest_log::{self as ql, Script};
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
}

impl Tap {
    /// A scene begins (QL_StartRecordingAction): the player faces `facing`, the scene began as `start`.
    pub fn begin(&mut self, facing: Facing, start: Start) {
        self.recorder = Some(Recorder::start(facing, self.scene_num % ql::SCENE_COUNT));
        self.start = Some(start);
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
