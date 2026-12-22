//! Recording the quest log (pret `src/quest_log.c`, `quest_log_events.c`): slice 2 of the quest log (design: firered-build fixer2-runs/quest-log-plan.md). While a scene is
//! recorded the game keeps a buffer of ACTIONS (the player's field input each tick, the player's and the people's steps, a change of the player's picture), each
//! with the number of ticks to wait before it; every tick the new ones are packed into the scene's 128-word script (`quest_log::Script`). This module is the
//! recording's logic only, with the game's facts passed in (is the player locked, which way he faces): nothing here reads the game, nothing plays yet.
use crate::quest_log::{self as ql, Action, Script};

/// Actions the buffer holds (quest_log.c SCRIPT_BUFFER_SIZE: the script's 256 bytes over an 8-byte QuestLogAction).
pub const MAX_ACTIONS: usize = 32;
/// The playback states (constants/quest_log.h QL_PLAYBACK_STATE_*).
pub const STATE_STOPPED: u8 = 0;
pub const STATE_RUNNING: u8 = 1;
pub const STATE_RECORDING: u8 = 2;
pub const STATE_ACTION_END: u8 = 3;
pub const STATE_RECORDING_NO_DELAY: u8 = 4;
/// Scene start types (constants/quest_log.h QL_START_*); 0 is a scene never recorded.
pub const START_NORMAL: u8 = 1;
pub const START_WARP: u8 = 2;
/// The face-in-place movements (constants/event_object_movement.h); any movement id above FACE_RIGHT is a step.
pub const FACE_DOWN: u8 = 0;
pub const FACE_UP: u8 = 1;
pub const FACE_LEFT: u8 = 2;
pub const FACE_RIGHT: u8 = 3;
/// The field-input bits kept (quest_log.c QL_RecordFieldInput: `& 0x00FF00F3`).
pub const FIELD_INPUT_KEEP: u32 = 0x00FF_00F3;

/// The way the player faces when a scene starts (ResetActions' GetPlayerFacingDirection).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    None,
    South,
    East,
    North,
    West,
}

/// An action as the buffer holds it before it is packed.
fn blank() -> Action {
    Action { kind: ql::ACTION_SCENE_END, duration: 0xFFFF, data: [0; 4] }
}

/// The recording of one scene (quest_log.c's sQuestLogActionRecordBuffer, gQuestLogCurActionIdx, sNextActionDelay, sLastQuestLogCursor, sRecordSequenceStartIdx,
/// gQuestLogPlaybackState and gQuestLogRecordingPointer).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorder {
    pub actions: [Action; MAX_ACTIONS],
    pub cur: usize,
    pub delay: u16,
    pub last_cursor: usize,
    pub start_idx: usize,
    pub state: u8,
    pub script: Script,
    /// gQuestLogRecordingPointer is NULL: the script ran out of room.
    pub pointer_null: bool,
    /// gQuestLogState == QL_STATE_RECORDING.
    pub recording: bool,
    /// sCurrentSceneNum.
    pub scene_num: usize,
}

impl Default for Recorder {
    fn default() -> Self {
        Recorder {
            actions: [blank(); MAX_ACTIONS],
            cur: 0,
            delay: 0,
            last_cursor: 0,
            start_idx: 0,
            state: STATE_STOPPED,
            script: Script::default(),
            pointer_null: false,
            recording: false,
            scene_num: 0,
        }
    }
}

impl Recorder {
    /// QL_StartRecordingAction's action side (ResetActions(RECORDING), then TryRecordActionSequence): every slot is a scene end of duration 0xFFFF; the first action
    /// turns the player to the way he faces (a movement, duration 0), the second is an empty input; both are packed at once and the state is RECORDING.
    pub fn start(facing: Facing, scene_num: usize) -> Recorder {
        let mut r = Recorder { scene_num, ..Recorder::default() };
        let face = match facing {
            Facing::None | Facing::South => FACE_DOWN,
            Facing::East => FACE_RIGHT,
            Facing::North => FACE_UP,
            Facing::West => FACE_LEFT,
        };
        r.actions[0] = Action { kind: ql::ACTION_MOVEMENT, duration: 0, data: [0, 0, 0, face] };
        r.actions[1] = Action { kind: ql::ACTION_INPUT, duration: 0, data: [0; 4] };
        r.cur = 2;
        r.state = STATE_RECORDING;
        r.recording = true;
        r.try_record_sequence();
        r
    }

    fn at_end(&self) -> bool {
        self.cur >= MAX_ACTIONS
    }

    fn push(&mut self, a: Action) {
        self.actions[self.cur] = a;
        self.cur += 1;
    }

    /// QuestLogRecordPlayerStep: a step, or a turn to a way he did not face, unless the buffer is full or the field is locked.
    pub fn record_player_step(&mut self, movement: u8, locked: bool) {
        if self.at_end() || locked {
            return;
        }
        if movement != self.actions[self.last_cursor].data[3] || movement > FACE_RIGHT {
            self.last_cursor = self.cur;
            let delay = self.delay;
            self.push(Action { kind: ql::ACTION_MOVEMENT, duration: delay, data: [0, 0, 0, movement] });
            self.delay = 0;
        }
    }

    /// QuestLogRecordPlayerStepWithDuration: always recorded (unless the buffer is full); the next action waits `duration`.
    pub fn record_player_step_with_duration(&mut self, movement: u8, duration: u8) {
        if self.at_end() {
            return;
        }
        self.last_cursor = self.cur;
        let delay = self.delay;
        self.push(Action { kind: ql::ACTION_MOVEMENT, duration: delay, data: [0, 0, 0, movement] });
        self.delay = u16::from(duration);
    }

    /// QuestLogRecordNPCStep: a person's step (his local id, the map's number and group), unless the buffer is full or the field is locked.
    pub fn record_npc_step(&mut self, local_id: u8, map_num: u8, map_group: u8, movement: u8, locked: bool) {
        if self.at_end() || locked {
            return;
        }
        let delay = self.delay;
        self.push(Action { kind: ql::ACTION_MOVEMENT, duration: delay, data: [local_id, map_num, map_group, movement] });
        self.delay = 0;
    }

    /// QuestLogRecordNPCStepWithDuration.
    pub fn record_npc_step_with_duration(&mut self, local_id: u8, map_num: u8, map_group: u8, movement: u8, duration: u8) {
        if self.at_end() {
            return;
        }
        let delay = self.delay;
        self.push(Action { kind: ql::ACTION_MOVEMENT, duration: delay, data: [local_id, map_num, map_group, movement] });
        self.delay = u16::from(duration);
    }

    /// QuestLogRecordPlayerAvatarGfxTransition: a change of the player's picture (on foot, bike, surf, fishing...), local id 0.
    pub fn record_gfx_change(&mut self, gfx_state: u8) {
        if self.at_end() {
            return;
        }
        let delay = self.delay;
        self.push(Action { kind: ql::ACTION_GFX_CHANGE, duration: delay, data: [0, 0, 0, gfx_state] });
        self.delay = 0;
    }

    /// QuestLogRecordPlayerAvatarGfxTransitionWithDuration.
    pub fn record_gfx_change_with_duration(&mut self, gfx_state: u8, duration: u8) {
        if self.at_end() {
            return;
        }
        let delay = self.delay;
        self.push(Action { kind: ql::ACTION_GFX_CHANGE, duration: delay, data: [0, 0, 0, gfx_state] });
        self.delay = u16::from(duration);
    }

    /// QL_RecordFieldInput: the tick's field input, only the bits `FIELD_INPUT_KEEP` (the A button, wild-encounter check, held directions, a step taken, the B
    /// button, the direction pressed), as four bytes; the next action waits one tick when the field is locked and none when it is not.
    pub fn record_field_input(&mut self, input: u32, locked: bool) {
        if self.at_end() {
            return;
        }
        let d = input & FIELD_INPUT_KEEP;
        let delay = self.delay;
        self.push(Action { kind: ql::ACTION_INPUT, duration: delay, data: d.to_le_bytes() });
        self.delay = u16::from(locked);
    }

    /// QuestLog_OnEscalatorWarp(OUT) while recording: an empty action, then the state is RECORDING_NO_DELAY. (The way IN changes nothing while recording.)
    pub fn escalator_out(&mut self) {
        if self.state == STATE_RECORDING {
            let delay = self.delay;
            self.push(Action { kind: ql::ACTION_EMPTY, duration: delay, data: [0; 4] });
            self.delay = 0;
            self.state = STATE_RECORDING_NO_DELAY;
        }
    }

    /// TryRecordActionSequence: pack the actions since the last call into the script (a movement or a graphics change as a movement command, everything else as an
    /// input). false (and the state STOPPED) when the script ran out of room; a stopped recording gets its scene end and false. true: more can be recorded.
    pub fn try_record_sequence(&mut self) -> bool {
        for i in self.start_idx..self.cur {
            if self.pointer_null {
                return false;
            }
            let a = self.actions[i];
            if !self.script.record_action(&a) {
                self.pointer_null = true;
                self.state = STATE_STOPPED;
                return false;
            }
        }
        if self.state == STATE_STOPPED {
            if !self.pointer_null && !self.script.record_scene_end() {
                self.pointer_null = true;
            }
            return false;
        }
        self.start_idx = self.cur;
        true
    }

    /// RecordSceneEnd: the scene's end command, then the next scene's number (they wrap at SCENE_COUNT).
    fn record_scene_end(&mut self) {
        if !self.pointer_null && !self.script.record_scene_end() {
            self.pointer_null = true;
        }
        self.scene_num += 1;
        if self.scene_num >= ql::SCENE_COUNT {
            self.scene_num = 0;
        }
    }

    /// QLogCB_Recording, one tick: when the script is full the recording stops with its scene end.
    pub fn tick(&mut self) {
        if !self.try_record_sequence() {
            self.state = STATE_STOPPED;
            self.record_scene_end();
            self.recording = false;
        }
    }

    /// QL_RecordWait: a wait command in the script and one more action counted.
    pub fn record_wait(&mut self, duration: u16) {
        if !self.pointer_null && !self.script.record_wait(duration) {
            self.pointer_null = true;
        }
        self.cur += 1;
    }

    /// QL_FinishRecordingScene: an event ends the scene: the actions so far, the scene end, the recording over.
    pub fn finish(&mut self) {
        if self.recording {
            self.try_record_sequence();
            self.record_scene_end();
            self.recording = false;
            self.pointer_null = true;
            self.state = STATE_STOPPED;
        }
    }

    /// QuestLog_CutRecording (the game is saved mid-scene): the actions so far, a wait of one tick, the scene end, the recording over.
    pub fn cut(&mut self) {
        if self.state != STATE_STOPPED && self.recording {
            self.try_record_sequence();
            self.record_wait(1);
            self.record_scene_end();
            self.state = STATE_STOPPED;
            self.recording = false;
        }
    }
}

/// QL_StartRecordingAction: a link event or a departure starts a scene by warp, any other by a normal start.
pub fn start_type_for(event_id: u16) -> u8 {
    if (ql::ev::LINK_TRADED..=ql::ev::LINK_BATTLED_UNION).contains(&event_id) || event_id == ql::ev::DEPARTED {
        START_WARP
    } else {
        START_NORMAL
    }
}

/// One object event template as a scene keeps it (global.h QuestLogObjectEventTemplate: 8-bit magnitudes and a sign bit for each of x and y).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Template {
    pub x: u8,
    pub neg_x: bool,
    pub y: u8,
    pub neg_y: bool,
    pub elevation: u8,
    pub movement_type: u8,
}

/// SetNPCInitialCoordsAtScene for one template: a negative coordinate is stored as its magnitude (low 8 bits) with the sign bit set.
pub fn pack_template(x: i16, y: i16, elevation: u8, movement_type: u8) -> Template {
    Template {
        x: if x < 0 { (-i32::from(x)) as u8 } else { x as u8 },
        neg_x: x < 0,
        y: if y < 0 { (-i32::from(y)) as u8 } else { y as u8 },
        neg_y: y < 0,
        elevation: elevation & 0x3F,
        movement_type,
    }
}

/// BackUpTrainerRematches: the first 64 of the rematch flags as 4 words, bit j of word i = flag 16 * i + j.
pub fn pack_rematches(flags: &[u8]) -> [u16; 4] {
    let mut vars = [0u16; 4];
    for (i, v) in vars.iter_mut().enumerate() {
        for j in 0..16 {
            if flags.get(16 * i + j).copied().unwrap_or(0) != 0 {
                *v += 1 << j;
            }
        }
    }
    vars
}

/// One saved scene: how it starts, where, and its script (global.h QuestLogScene; the object events, flags, vars and templates join in a later slice).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scene {
    pub start_type: u8,
    pub map_group: u8,
    pub map_num: u8,
    pub warp_id: u8,
    pub x: i16,
    pub y: i16,
    pub script: Script,
}

/// SortQuestLogInSav1 (as SaveQuestLogData does after cutting the recording): the recorded scenes (start type not 0) in the order they happened, oldest first,
/// starting from the current scene's number; the new current number is the count wrapped at SCENE_COUNT.
pub fn sort_scenes(scenes: &[Scene; ql::SCENE_COUNT], current: usize) -> ([Scene; ql::SCENE_COUNT], usize) {
    let mut out: [Scene; ql::SCENE_COUNT] = Default::default();
    let mut count = 0;
    let mut n = current;
    for _ in 0..ql::SCENE_COUNT {
        if n >= ql::SCENE_COUNT {
            n = 0;
        }
        if scenes[n].start_type != 0 {
            out[count] = scenes[n].clone();
            count += 1;
        }
        n += 1;
    }
    (out, count % ql::SCENE_COUNT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(r: &mut Recorder, m: u8) {
        r.record_player_step_with_duration(m, 0);
    }

    /// ResetActions(RECORDING) and the first TryRecordActionSequence: a turn to the way he faces and an empty input, packed at once; nothing faces "none" but down.
    #[test]
    fn a_scene_starts_with_a_turn_to_his_facing_and_an_empty_input() {
        for (f, m) in [(Facing::South, FACE_DOWN), (Facing::None, FACE_DOWN), (Facing::East, FACE_RIGHT), (Facing::North, FACE_UP), (Facing::West, FACE_LEFT)] {
            let r = Recorder::start(f, 0);
            assert_eq!((r.cur, r.state, r.start_idx), (2, STATE_RECORDING, 2), "{f:?}");
            assert_eq!(&r.script.words[..8], &[ql::ev::MOVEMENT, 0, 0, u16::from(m) << 8, ql::ev::INPUT, 0, 0, 0], "{f:?}");
            assert_eq!(r.script.cursor, 8);
            assert!(r.actions[2..].iter().all(|a| a.kind == ql::ACTION_SCENE_END && a.duration == 0xFFFF), "the rest are scene ends");
        }
    }

    /// QuestLogRecordPlayerStep: a turn to the way he already faces is not recorded; a step is, always.
    #[test]
    fn the_same_turn_is_not_recorded_twice_but_every_step_is() {
        let mut r = Recorder::start(Facing::South, 0);
        r.record_player_step(FACE_DOWN, false);
        assert_eq!(r.cur, 2, "he already faces down");
        r.record_player_step(FACE_UP, false);
        assert_eq!((r.cur, r.last_cursor), (3, 2));
        r.record_player_step(FACE_UP, false);
        assert_eq!(r.cur, 3);
        r.record_player_step(0x10, false);
        r.record_player_step(0x10, false);
        assert_eq!((r.cur, r.last_cursor), (5, 4), "a step (above FACE_RIGHT) is recorded each time");
        assert_eq!(r.actions[2], Action { kind: ql::ACTION_MOVEMENT, duration: 0, data: [0, 0, 0, FACE_UP] });
    }

    /// While the field is locked (a message up) the plain steps are not recorded; the ones with a duration are.
    #[test]
    fn a_locked_field_records_no_plain_step() {
        let mut r = Recorder::start(Facing::South, 0);
        r.record_player_step(0x10, true);
        r.record_npc_step(3, 4, 5, 0x10, true);
        assert_eq!(r.cur, 2);
        r.record_player_step_with_duration(0x10, 6);
        r.record_npc_step_with_duration(3, 4, 5, 0x11, 2);
        assert_eq!(r.cur, 4);
    }

    /// The wait before an action is the one set by the action before it (sNextActionDelay): an input in a locked field makes the next wait one tick.
    #[test]
    fn each_action_carries_the_wait_the_one_before_set() {
        let mut r = Recorder::start(Facing::South, 0);
        r.record_player_step_with_duration(0x10, 7);
        assert_eq!((r.actions[2].duration, r.delay), (0, 7));
        r.record_npc_step(9, 1, 3, 0x12, false);
        assert_eq!((r.actions[3].duration, r.delay), (7, 0));
        assert_eq!(r.actions[3].data, [9, 1, 3, 0x12]);
        r.record_field_input(0, true);
        assert_eq!((r.actions[4].duration, r.delay), (0, 1));
        r.record_gfx_change(5);
        assert_eq!((r.actions[5].kind, r.actions[5].duration, r.actions[5].data, r.delay), (ql::ACTION_GFX_CHANGE, 1, [0, 0, 0, 5], 0));
    }

    /// QL_RecordFieldInput keeps the bits 0xF3 of byte 0 and all of byte 2 (the A button, wild check, held directions, step taken, B button, direction pressed).
    #[test]
    fn a_field_input_keeps_only_the_bits_the_game_keeps() {
        let mut r = Recorder::start(Facing::South, 0);
        r.record_field_input(0xFFFF_FFFF, false);
        assert_eq!(r.actions[2].data, [0xF3, 0x00, 0xFF, 0x00]);
        assert_eq!(r.actions[2].kind, ql::ACTION_INPUT);
    }

    /// The buffer holds 32 actions; past that nothing is recorded (RecordHeadAtEndOfEntry).
    #[test]
    fn the_buffer_holds_thirty_two_actions() {
        let mut r = Recorder::start(Facing::South, 0);
        for _ in 0..40 {
            r.record_field_input(1, false);
        }
        assert_eq!(r.cur, MAX_ACTIONS);
        r.record_player_step_with_duration(0x10, 1);
        r.record_gfx_change(1);
        r.record_npc_step_with_duration(1, 1, 1, 1, 1);
        assert_eq!(r.cur, MAX_ACTIONS);
    }

    /// TryRecordActionSequence packs only what is new since its last call, and an action of any kind but a movement or graphics change goes in as an input.
    #[test]
    fn each_tick_packs_only_the_new_actions() {
        let mut r = Recorder::start(Facing::South, 0);
        step(&mut r, 0x10);
        assert!(r.try_record_sequence());
        assert_eq!((r.script.cursor, r.start_idx), (12, 3));
        assert!(r.try_record_sequence(), "nothing new: nothing added");
        assert_eq!(r.script.cursor, 12);
        r.escalator_out();
        assert_eq!(r.state, STATE_RECORDING_NO_DELAY);
        assert!(r.try_record_sequence());
        assert_eq!(r.script.words[12], ql::ev::INPUT, "an empty action is an input command");
    }

    /// QuestLog_OnEscalatorWarp: leaving by an escalator while recording adds an empty action and drops the waits.
    #[test]
    fn an_escalator_out_is_an_empty_action_and_no_delay() {
        let mut r = Recorder::start(Facing::South, 0);
        r.record_player_step_with_duration(0x10, 5);
        r.escalator_out();
        assert_eq!((r.actions[3].kind, r.actions[3].duration, r.delay, r.state), (ql::ACTION_EMPTY, 5, 0, STATE_RECORDING_NO_DELAY));
        let mut s = Recorder::default();
        s.escalator_out();
        assert_eq!((s.cur, s.state), (0, STATE_STOPPED), "not recording: nothing happens");
    }

    /// When the 256 bytes are full TryRecordActionSequence fails, the state is STOPPED and the tick ends the scene (a scene end if one still fits).
    #[test]
    fn a_full_script_stops_the_recording_at_the_next_tick() {
        let mut r = Recorder::start(Facing::South, 0);
        for _ in 0..30 {
            r.record_field_input(1, false);
        }
        assert!(r.try_record_sequence());
        assert_eq!(r.script.cursor, 128, "32 actions of 4 words fill the script");
        assert!(r.recording && r.state == STATE_RECORDING, "a full script alone does not stop it: the next action does");
        let mut full = Recorder::start(Facing::South, 3);
        full.script.cursor = 126;
        full.start_idx = 0;
        full.record_field_input(1, false);
        full.tick();
        assert_eq!((full.state, full.recording, full.scene_num), (STATE_STOPPED, false, 0), "the scene ended and the next number wrapped from 3 to 0");
        assert!(full.pointer_null);
    }

    /// QL_FinishRecordingScene: the new actions, the scene end, then the next scene's number.
    #[test]
    fn an_event_finishes_the_scene_with_its_end_and_the_next_number() {
        let mut r = Recorder::start(Facing::South, 1);
        step(&mut r, 0x10);
        r.finish();
        assert_eq!(&r.script.words[8..13], &[ql::ev::MOVEMENT, 0, 0, 0x1000, ql::ev::SCENE_END]);
        assert_eq!((r.scene_num, r.recording, r.state), (2, false, STATE_STOPPED));
        let again = r.clone();
        r.finish();
        assert_eq!(r, again, "finished once: nothing more");
    }

    /// QuestLog_CutRecording (saving mid-scene): the new actions, a wait of 1, the scene end.
    #[test]
    fn saving_in_a_scene_cuts_it_with_a_wait_of_one_and_its_end() {
        let mut r = Recorder::start(Facing::South, 0);
        r.cut();
        assert_eq!(&r.script.words[8..11], &[ql::ev::WAIT, 1, ql::ev::SCENE_END]);
        assert_eq!((r.scene_num, r.recording, r.state), (1, false, STATE_STOPPED));
        assert_eq!(r.cur, 3, "the wait counts as one action");
        let again = r.clone();
        r.cut();
        assert_eq!(r, again);
    }

    /// QL_StartRecordingAction: a link event or a departure starts the scene by warp; anything else normally.
    #[test]
    fn a_link_event_or_a_departure_starts_by_warp() {
        for id in [ql::ev::LINK_TRADED, ql::ev::LINK_BATTLED_SINGLE, ql::ev::LINK_BATTLED_MULTI, ql::ev::LINK_BATTLED_UNION, ql::ev::DEPARTED] {
            assert_eq!(start_type_for(id), START_WARP, "{id}");
        }
        for id in [ql::ev::USED_ITEM, ql::ev::SWITCHED_PARTY_ORDER, ql::ev::LINK_TRADED - 1, ql::ev::LINK_BATTLED_UNION + 1, ql::ev::ARRIVED, ql::ev::DEFEATED_WILD_MON] {
            assert_eq!(start_type_for(id), START_NORMAL, "{id}");
        }
    }

    /// SetNPCInitialCoordsAtScene: a negative coordinate keeps its magnitude and a sign bit.
    #[test]
    fn a_negative_coordinate_is_stored_as_its_size_and_a_sign() {
        assert_eq!(pack_template(5, 7, 3, 9), Template { x: 5, neg_x: false, y: 7, neg_y: false, elevation: 3, movement_type: 9 });
        assert_eq!(pack_template(-5, -7, 3, 9), Template { x: 5, neg_x: true, y: 7, neg_y: true, elevation: 3, movement_type: 9 });
        assert_eq!(pack_template(-1, 0, 0, 0), Template { x: 1, neg_x: true, ..Template::default() });
        assert_eq!(pack_template(0, 0, 0xFF, 0).elevation, 0x3F, "six bits of elevation");
    }

    /// BackUpTrainerRematches: 64 flags, 16 to a word, the first flag the lowest bit.
    #[test]
    fn the_trainer_rematch_flags_are_packed_sixteen_to_a_word() {
        let mut flags = [0u8; 100];
        flags[0] = 1;
        flags[15] = 1;
        flags[16] = 1;
        flags[63] = 1;
        flags[64] = 1;
        assert_eq!(pack_rematches(&flags), [0x8001, 0x0001, 0x0000, 0x8000], "flag 64 and past are not kept");
        assert_eq!(pack_rematches(&[]), [0; 4]);
    }

    /// SortQuestLogInSav1: the recorded scenes, oldest first (from the current number round the ring), the empty ones dropped; the new current is the count.
    #[test]
    fn the_scenes_are_sorted_oldest_first_and_the_empty_ones_dropped() {
        let mk = |t: u8, x: i16| Scene { start_type: t, x, ..Scene::default() };
        let scenes = [mk(1, 10), mk(2, 11), mk(0, 0), mk(1, 13)];
        let (out, cur) = sort_scenes(&scenes, 3);
        assert_eq!(out.iter().map(|s| (s.start_type, s.x)).collect::<Vec<_>>(), vec![(1, 13), (1, 10), (2, 11), (0, 0)]);
        assert_eq!(cur, 3);
        let full = [mk(1, 0), mk(1, 1), mk(1, 2), mk(1, 3)];
        let (out, cur) = sort_scenes(&full, 2);
        assert_eq!(out.iter().map(|s| s.x).collect::<Vec<_>>(), vec![2, 3, 0, 1]);
        assert_eq!(cur, 0, "four scenes wrap to 0");
        assert_eq!(sort_scenes(&Default::default(), 0).1, 0);
    }
}
