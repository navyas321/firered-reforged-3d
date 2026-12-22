//! Playing the quest log back (pret `src/quest_log.c`): slice 3 of the quest log (design: firered-build fixer2-runs/quest-log-plan.md). A saved scene's script is read
//! into its ACTIONS (what the player and the people did, tick by tick) and the EVENT records between them (the sentences); `Player` replays the actions the way
//! QL_TryRunActions does and `Playback` times the sentences the way QuestLog_PlayCurrentEvent does. Pure logic: the game's facts (locked, the sentence's length)
//! are passed in; nothing here draws or moves anyone.
use crate::quest_log::{self as ql, Action, Script};
use crate::quest_log_record::{self as rec, Recorder, MAX_ACTIONS};

/// "No movement" in a person's slot and "no picture change" in the player's (MOVEMENT_ACTION_NONE, QL_PLAYER_GFX_NONE).
pub const NONE: u8 = 0xFF;
/// Events a scene can list (quest_log.c sEventData[32]) and the people whose movement is held (OBJECT_EVENT_TEMPLATES_COUNT).
pub const MAX_EVENTS: usize = 32;
pub const MAX_PEOPLE: usize = 64;

/// A scene read from its script (quest_log.c ReadQuestLogScriptFromSav1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Loaded {
    pub actions: [Action; MAX_ACTIONS],
    pub action_count: usize,
    /// The word offset of each event record, in order.
    pub events: Vec<usize>,
    /// QL_UpdateLastDepartedLocation for the first event (0 when it is not a departure).
    pub last_departed: u8,
}

/// Reads up to 32 commands from word 0: an action command (input, movement, graphics change, wait, scene end) fills the next action; any other is an event
/// record, listed and stepped over with its repeats. A command that does not fit or an id no event has ends the read.
pub fn read_script(script: &Script) -> Loaded {
    let mut out = Loaded::default();
    let mut at = 0;
    for _ in 0..MAX_EVENTS {
        if at >= ql::SCRIPT_WORDS {
            break;
        }
        match script.words[at] & ql::CMD_EVENT_MASK {
            ql::ev::INPUT | ql::ev::GFX_CHANGE | ql::ev::MOVEMENT | ql::ev::SCENE_END | ql::ev::WAIT => match script.load_action(at) {
                Some((a, next)) => {
                    out.actions[out.action_count] = a;
                    out.action_count += 1;
                    at = next;
                }
                None => break,
            },
            _ => match script.skip_command(at) {
                Some((id, _, next)) => {
                    if out.events.is_empty() {
                        out.last_departed = if id == ql::ev::DEPARTED { ((script.words[at + 2] >> 8) as u8).wrapping_add(1) } else { 0 };
                    }
                    out.events.push(at);
                    at = next;
                }
                None => break,
            },
        }
    }
    out
}

/// The replay of a scene's actions (quest_log.c gQuestLogCurActionIdx, sNextActionDelay, sMovementScripts, gQuestLogFieldInput).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub actions: [Action; MAX_ACTIONS],
    pub cur: usize,
    pub delay: u16,
    pub state: u8,
    /// Per person (0 = the player): the movement to start, then the picture change to make (NONE = nothing).
    pub held: [[u8; 2]; MAX_PEOPLE],
    pub field_input: u32,
}

impl Default for Player {
    fn default() -> Self {
        Player { actions: [Action::default(); MAX_ACTIONS], cur: 0, delay: 0, state: rec::STATE_STOPPED, held: [[NONE; 2]; MAX_PEOPLE], field_input: 0 }
    }
}

impl Player {
    /// ResetActions(RUNNING): nothing held, the first action's wait and (for the player) its movement ready, the state RUNNING.
    pub fn start(actions: [Action; MAX_ACTIONS]) -> Player {
        let mut p = Player { actions, cur: 0, delay: actions[0].duration, state: rec::STATE_RUNNING, held: [[NONE; 2]; MAX_PEOPLE], field_input: 0 };
        p.held[0] = [actions[0].data[3], NONE];
        p
    }

    /// QL_TryRunActions in the RUNNING state, once a tick: counts a wait down; when it is over, plays actions until one has a wait (or the scene ends). A locked field
    /// (a message up) holds everything. The ACTION_END and STOPPED states do nothing.
    pub fn try_run(&mut self, locked: bool) {
        if self.state != rec::STATE_RUNNING {
            return;
        }
        if self.cur >= MAX_ACTIONS || locked {
            if self.cur >= MAX_ACTIONS {
                self.state = rec::STATE_STOPPED;
            }
            return;
        }
        if self.delay != 0 {
            self.delay -= 1;
            return;
        }
        loop {
            let a = self.actions[self.cur];
            match a.kind {
                ql::ACTION_MOVEMENT => {
                    if let Some(h) = self.held.get_mut(a.data[0] as usize) {
                        h[0] = a.data[3];
                    }
                }
                ql::ACTION_GFX_CHANGE => {
                    if let Some(h) = self.held.get_mut(a.data[0] as usize) {
                        h[1] = a.data[3];
                    }
                }
                ql::ACTION_INPUT => self.field_input = u32::from_le_bytes(a.data),
                ql::ACTION_EMPTY => self.state = rec::STATE_ACTION_END,
                ql::ACTION_SCENE_END => self.state = rec::STATE_STOPPED,
                _ => {}
            }
            if self.state == rec::STATE_STOPPED {
                break;
            }
            self.cur += 1;
            if self.cur >= MAX_ACTIONS {
                self.state = rec::STATE_STOPPED;
                break;
            }
            self.delay = self.actions[self.cur].duration;
            if self.state == rec::STATE_ACTION_END || !(self.delay == 0 || self.delay == 0xFFFF) {
                break;
            }
        }
    }

    /// QL_UpdateObject for a person: the movement to start now (and cleared), if any.
    pub fn take_movement(&mut self, person: usize) -> Option<u8> {
        let h = self.held.get_mut(person)?;
        let m = h[0];
        h[0] = NONE;
        (m != NONE).then_some(m)
    }

    /// QL_UpdateObject for the player's picture change: the state to change to now (and cleared), if any.
    pub fn take_gfx(&mut self) -> Option<u8> {
        let g = self.held[0][1];
        self.held[0][1] = NONE;
        (g != NONE).then_some(g)
    }
}

impl Recorder {
    /// QL_TryRunActions in the RECORDING state, once a tick: a tick the field is not locked adds one to the next action's wait, and a full buffer stops it.
    pub fn count_tick(&mut self, locked: bool) {
        if self.state == rec::STATE_RECORDING && !locked {
            self.delay += 1;
            if self.cur >= MAX_ACTIONS {
                self.state = rec::STATE_STOPPED;
            }
        }
    }
}

/// GetQuestLogTextDisplayDuration: how many ticks a sentence stays, by its length without the line breaks.
pub fn text_duration(chars: usize) -> u8 {
    match chars {
        0..=19 => 0x5F,
        20..=35 => 0x7F,
        36..=45 => 0xBF,
        _ => 0xFF,
    }
}

/// What a playback tick asks the game to do (the pieces of QuestLog_PlayCurrentEvent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    /// TogglePlaybackStateForOverworldLock(2): the overworld goes on.
    pub unlock: bool,
    /// QuestLog_CloseTextWindow.
    pub close_window: bool,
    /// DrawSceneDescription: a new sentence goes up.
    pub draw: bool,
    /// TogglePlaybackStateForOverworldLock(1): the overworld holds while it shows.
    pub lock: bool,
}

/// The sentence a tick loaded: its length without line breaks, and whether it is the first of its run (the repeat tracker's counter is 0, so the cursor moves on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loaded1 {
    pub chars: usize,
    pub first_of_run: bool,
}

/// quest_log.c PlaybackControl.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Playback {
    pub state: u8,
    pub playing_event: bool,
    pub cursor: usize,
    pub timer: u8,
    pub overlap_timer: u8,
}

impl Playback {
    /// QuestLog_PlayCurrentEvent: while a sentence shows (state 1) its timer counts down; at 0 the overworld goes on and the sentence may overlap the play for 15 more
    /// ticks, then its window closes. Whenever the cursor has an event to load (`next`) and no sentence is showing, it goes up: the timer is set by its length and,
    /// for the first of a run, the cursor moves on.
    pub fn play_current(&mut self, next: Option<Loaded1>) -> Tick {
        let mut t = Tick::default();
        if self.state == 1 {
            self.timer = self.timer.wrapping_sub(1);
            if self.timer != 0 {
                return t;
            }
            self.state = 0;
            self.playing_event = true;
            t.unlock = true;
        }
        if self.playing_event {
            self.overlap_timer += 1;
            if self.overlap_timer > 15 {
                t.close_window = true;
                self.playing_event = false;
                self.overlap_timer = 0;
            }
        }
        if self.cursor < MAX_EVENTS {
            if let Some(n) = next {
                if self.state == 0 {
                    self.state = 1;
                    self.playing_event = false;
                    self.overlap_timer = 0;
                    self.timer = text_duration(n.chars);
                    if n.first_of_run {
                        self.cursor += 1;
                    }
                    if self.cursor > MAX_EVENTS {
                        t.lock = false;
                        return t;
                    }
                    t.draw = true;
                }
                t.lock = true;
            }
        }
        t
    }

    /// QLogCB_Playback's test: whether the scene is over, i.e. no actions run, no sentence is up and no event is left at the cursor.
    pub fn scene_is_over(&self, actions_stopped: bool, events_left: bool) -> bool {
        actions_stopped && self.state != 1 && !(self.cursor < MAX_EVENTS && events_left)
    }

    /// QL_IsTrainerSightDisabled: no trainer sees him while the actions are stopped or a sentence is up (state 1) or being closed (2).
    pub fn trainer_sight_disabled(&self, actions_stopped: bool) -> bool {
        actions_stopped || self.state == 1 || self.state == 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(kind: u8, duration: u16, data: [u8; 4]) -> Action {
        Action { kind, duration, data }
    }

    fn scene(list: &[Action]) -> [Action; MAX_ACTIONS] {
        let mut a = [act(ql::ACTION_SCENE_END, 0xFFFF, [0; 4]); MAX_ACTIONS];
        a[..list.len()].copy_from_slice(list);
        a
    }

    /// A recorded scene reads back as the same actions, and an event record between them is listed, not turned into an action.
    #[test]
    fn a_recorded_script_reads_back_as_its_actions_and_events() {
        let mut r = Recorder::start(rec::Facing::East, 0);
        r.record_player_step_with_duration(0x10, 3);
        r.record_npc_step(4, 1, 3, 0x12, false);
        r.record_gfx_change(7);
        r.try_record_sequence();
        let mut tr = ql::Tracker::default();
        ql::update_repeat(&mut tr, ql::ev::DEPARTED, 5);
        assert!(r.script.record_event(&tr, ql::ev::DEPARTED, 5, &[0x0900 | 0x0001]));
        r.finish();
        let l = read_script(&r.script);
        assert_eq!(l.events.len(), 1);
        assert_eq!(l.last_departed, 0x09 + 1, "the departure's place + 1");
        assert_eq!(&l.actions[..2], &r.actions[..2]);
        assert_eq!(l.actions[2], act(ql::ACTION_MOVEMENT, 0, [0, 0, 0, 0x10]));
        assert_eq!(l.actions[3], act(ql::ACTION_MOVEMENT, 3, [4, 1, 3, 0x12]));
        assert_eq!(l.actions[4], act(ql::ACTION_GFX_CHANGE, 0, [0, 0, 0, 7]));
        assert_eq!(l.actions[5].kind, ql::ACTION_SCENE_END);
    }

    /// An event that is not a departure leaves last_departed 0; an empty script reads as inputs (id 0) until the 32 reads are used, as the game does.
    #[test]
    fn a_first_event_that_is_not_a_departure_has_no_departed_place() {
        let mut s = Script::default();
        let mut tr = ql::Tracker::default();
        ql::update_repeat(&mut tr, ql::ev::USED_PKMN_CENTER, 0);
        assert!(s.record_event(&tr, ql::ev::USED_PKMN_CENTER, 0, &[]));
        let l = read_script(&s);
        assert_eq!((l.events.clone(), l.last_departed), (vec![0], 0));
        assert_eq!(l.action_count, 31, "the zero words after it read as inputs, one per read");
        assert_eq!(read_script(&Script::default()).action_count, 32);
    }

    /// ResetActions(RUNNING): the first action's wait is the delay and its movement is the player's, ready to start.
    #[test]
    fn a_replay_starts_with_the_first_action_ready() {
        let p = Player::start(scene(&[act(ql::ACTION_MOVEMENT, 4, [0, 0, 0, rec::FACE_LEFT])]));
        assert_eq!((p.cur, p.delay, p.state, p.held[0], p.held[1]), (0, 4, rec::STATE_RUNNING, [rec::FACE_LEFT, NONE], [NONE; 2]));
    }

    /// The wait counts down one a tick; the actions then play in order up to the next one that has a wait.
    #[test]
    fn a_replay_waits_then_plays_the_actions_up_to_the_next_wait() {
        let mut p = Player::start(scene(&[
            act(ql::ACTION_MOVEMENT, 2, [0, 0, 0, 0x10]),
            act(ql::ACTION_MOVEMENT, 0, [5, 1, 3, 0x11]),
            act(ql::ACTION_GFX_CHANGE, 0, [0, 0, 0, 9]),
            act(ql::ACTION_INPUT, 3, [0xF3, 0, 0xFF, 0]),
            act(ql::ACTION_SCENE_END, 0, [0; 4]),
        ]));
        p.try_run(false);
        p.try_run(false);
        assert_eq!((p.cur, p.delay), (0, 0), "two ticks of wait");
        p.try_run(false);
        assert_eq!(p.cur, 3, "the three actions with no wait ran and the fourth has one");
        assert_eq!(p.delay, 3);
        assert_eq!((p.take_movement(0), p.take_movement(0), p.take_movement(5), p.take_gfx(), p.take_gfx()), (Some(0x10), None, Some(0x11), Some(9), None));
        for _ in 0..4 {
            p.try_run(false);
        }
        assert_eq!(p.field_input, 0x00FF_00F3);
        assert_eq!((p.state, p.cur), (rec::STATE_STOPPED, 4), "the scene end stops it where it stands");
        p.try_run(false);
        assert_eq!(p.cur, 4);
    }

    /// A message up (the field locked) holds the replay: the wait does not count and nothing plays.
    #[test]
    fn a_locked_field_holds_the_replay() {
        let mut p = Player::start(scene(&[act(ql::ACTION_MOVEMENT, 2, [0, 0, 0, 0x10]), act(ql::ACTION_INPUT, 5, [1, 0, 0, 0])]));
        p.try_run(true);
        p.try_run(true);
        assert_eq!((p.delay, p.cur), (2, 0));
        p.try_run(false);
        assert_eq!(p.delay, 1);
    }

    /// An empty action ends the run in ACTION_END (the game waits for the overworld), and a wait of 0xFFFF is passed over like 0.
    #[test]
    fn an_empty_action_pauses_the_replay_in_action_end() {
        let mut p = Player::start(scene(&[act(ql::ACTION_EMPTY, 0, [0; 4]), act(ql::ACTION_INPUT, 0, [1, 0, 0, 0])]));
        p.try_run(false);
        assert_eq!((p.state, p.cur), (rec::STATE_ACTION_END, 1));
        p.try_run(false);
        assert_eq!(p.cur, 1, "nothing runs while it waits");
        let mut q = Player::start(scene(&[act(ql::ACTION_WAIT, 0, [0; 4]), act(ql::ACTION_INPUT, 0xFFFF, [2, 0, 0, 0]), act(ql::ACTION_INPUT, 0, [3, 0, 0, 0])]));
        q.try_run(false);
        assert_eq!((q.field_input, q.cur), (3, 3), "0 and 0xFFFF waits run straight on, up to the scene end");
    }

    /// A buffer played to its end stops (32 actions).
    #[test]
    fn a_replay_that_reaches_the_end_of_the_buffer_stops() {
        let all = [act(ql::ACTION_INPUT, 0, [1, 0, 0, 0]); MAX_ACTIONS];
        let mut p = Player::start(all);
        p.try_run(false);
        assert_eq!((p.state, p.cur), (rec::STATE_STOPPED, MAX_ACTIONS));
    }

    /// A person or movement number past the 64 held slots is ignored rather than breaking the replay.
    #[test]
    fn a_person_past_the_table_is_ignored() {
        let mut p = Player::start(scene(&[act(ql::ACTION_MOVEMENT, 0, [200, 0, 0, 0x10]), act(ql::ACTION_GFX_CHANGE, 1, [201, 0, 0, 3])]));
        p.try_run(false);
        assert_eq!(p.cur, 1);
        assert_eq!(p.take_movement(200), None);
    }

    /// While recording, each tick the field is not locked adds one to the next wait; a full buffer stops it.
    #[test]
    fn recording_counts_the_ticks_it_is_not_locked() {
        let mut r = Recorder::start(rec::Facing::South, 0);
        r.count_tick(false);
        r.count_tick(true);
        r.count_tick(false);
        assert_eq!(r.delay, 2);
        r.cur = MAX_ACTIONS;
        r.count_tick(false);
        assert_eq!(r.state, rec::STATE_STOPPED);
        let mut n = Recorder::start(rec::Facing::South, 0);
        n.state = rec::STATE_RECORDING_NO_DELAY;
        n.count_tick(false);
        assert_eq!(n.delay, 0, "after an escalator it counts nothing");
    }

    /// GetQuestLogTextDisplayDuration: 95, 127, 191 or 255 ticks by the sentence's length.
    #[test]
    fn a_sentence_stays_longer_the_longer_it_is() {
        for (n, d) in [(0, 0x5F), (19, 0x5F), (20, 0x7F), (35, 0x7F), (36, 0xBF), (45, 0xBF), (46, 0xFF), (400, 0xFF)] {
            assert_eq!(text_duration(n), d, "{n}");
        }
    }

    /// A sentence goes up (and the overworld locks), stays its duration, then the overworld goes on and its window closes 16 ticks later.
    #[test]
    fn a_sentence_goes_up_stays_then_closes_after_the_overworld_resumes() {
        let mut p = Playback::default();
        let s = Loaded1 { chars: 10, first_of_run: true };
        let t = p.play_current(Some(s));
        assert_eq!(t, Tick { draw: true, lock: true, ..Tick::default() });
        assert_eq!((p.state, p.timer, p.cursor), (1, 0x5F, 1));
        for _ in 0..0x5E {
            assert_eq!(p.play_current(None), Tick::default());
        }
        let t = p.play_current(None);
        assert!(t.unlock && !t.close_window);
        assert_eq!((p.state, p.playing_event), (0, true));
        for i in 1..=14 {
            assert_eq!(p.play_current(None).close_window, false, "tick {i}");
        }
        assert!(p.play_current(None).close_window);
        assert!(!p.playing_event);
    }

    /// A repeat (not the first of its run) does not move the cursor on.
    #[test]
    fn a_repeated_sentence_keeps_the_cursor() {
        let mut p = Playback::default();
        p.play_current(Some(Loaded1 { chars: 50, first_of_run: false }));
        assert_eq!((p.cursor, p.timer), (0, 0xFF));
    }

    /// QLogCB_Playback: the scene is over when the actions have stopped, no sentence is up and no event is left; the trainers cannot see him meanwhile.
    #[test]
    fn the_scene_is_over_when_actions_and_sentences_are_done() {
        let idle = Playback::default();
        assert!(idle.scene_is_over(true, false));
        assert!(!idle.scene_is_over(false, false));
        assert!(!idle.scene_is_over(true, true), "an event is left");
        assert!(!Playback { state: 1, ..idle }.scene_is_over(true, false));
        assert!(Playback { cursor: 32, ..idle }.scene_is_over(true, true), "the cursor is past the list");
        assert!(idle.trainer_sight_disabled(true) && Playback { state: 1, ..idle }.trainer_sight_disabled(false) && Playback { state: 2, ..idle }.trainer_sight_disabled(false));
        assert!(!idle.trainer_sight_disabled(false));
    }
}
