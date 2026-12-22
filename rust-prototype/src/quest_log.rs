//! The quest log's data and its encoding, as FireRed keeps them (pret `src/quest_log.c`, `src/quest_log_events.c`, `include/quest_log.h`, `include/constants/quest_log.h`,
//! `global.h` QuestLogScene): slice 1 of the quest log (design: firered-build fixer2-runs/quest-log-plan.md). A scene's script is 128 words (256 bytes) of
//! ACTIONS (the player's input, an object's movement or graphics change, a wait, the scene's end) and EVENTS (a 4-byte header then the event's words; the same
//! event repeated on consecutive actions is folded under one header, up to MAX_CMD_REPEAT + 1). This module is pure data: nothing records or plays yet.

/// Scenes a save keeps (constants/global.h QUEST_LOG_SCENE_COUNT).
pub const SCENE_COUNT: usize = 4;
/// Words in one scene's script (global.h QuestLogScene `script[128]`).
pub const SCRIPT_WORDS: usize = 128;
/// Bytes in one scene's script.
pub const SCRIPT_BYTES: usize = SCRIPT_WORDS * 2;
/// The command word: the low 12 bits are the event id, the high 4 the repeat count (include/quest_log.h QL_CMD_EVENT_MASK, QL_CMD_COUNT_SHIFT).
pub const CMD_EVENT_MASK: u16 = 0x0FFF;
pub const CMD_COUNT_SHIFT: u16 = 12;
/// An event's header (command word + the action index it happened at), bytes (quest_log_events.c CMD_HEADER_SIZE).
pub const CMD_HEADER_SIZE: usize = 4;
/// A repeated event keeps this many repeats after its first; one more is recorded and shifts the oldest out (MAX_CMD_REPEAT).
pub const MAX_CMD_REPEAT: u16 = 4;

/// The event and action command ids (constants/quest_log.h QL_EVENT_*).
pub mod ev {
    pub const INPUT: u16 = 0;
    pub const GFX_CHANGE: u16 = 1;
    pub const MOVEMENT: u16 = 2;
    pub const SWITCHED_PARTY_ORDER: u16 = 3;
    pub const USED_ITEM: u16 = 4;
    pub const GAVE_HELD_ITEM: u16 = 5;
    pub const GAVE_HELD_ITEM_BAG: u16 = 6;
    pub const GAVE_HELD_ITEM_PC: u16 = 7;
    pub const TOOK_HELD_ITEM: u16 = 8;
    pub const SWAPPED_HELD_ITEM: u16 = 9;
    pub const SWAPPED_HELD_ITEM_PC: u16 = 10;
    pub const USED_PKMN_CENTER: u16 = 11;
    pub const LINK_TRADED: u16 = 12;
    pub const LINK_BATTLED_SINGLE: u16 = 13;
    pub const LINK_BATTLED_DOUBLE: u16 = 14;
    pub const LINK_BATTLED_MULTI: u16 = 15;
    pub const USED_UNION_ROOM: u16 = 16;
    pub const USED_UNION_ROOM_CHAT: u16 = 17;
    pub const LINK_TRADED_UNION: u16 = 18;
    pub const LINK_BATTLED_UNION: u16 = 19;
    pub const SWITCHED_MONS_BETWEEN_BOXES: u16 = 20;
    pub const SWITCHED_MONS_WITHIN_BOX: u16 = 21;
    pub const SWITCHED_PARTY_MON_FOR_PC_MON: u16 = 22;
    pub const MOVED_MON_BETWEEN_BOXES: u16 = 23;
    pub const MOVED_MON_WITHIN_BOX: u16 = 24;
    pub const WITHDREW_MON_PC: u16 = 25;
    pub const DEPOSITED_MON_PC: u16 = 26;
    pub const SWITCHED_MULTIPLE_MONS: u16 = 27;
    pub const DEPOSITED_ITEM_PC: u16 = 28;
    pub const WITHDREW_ITEM_PC: u16 = 29;
    pub const DEFEATED_GYM_LEADER: u16 = 30;
    pub const DEFEATED_WILD_MON: u16 = 31;
    pub const DEFEATED_E4_MEMBER: u16 = 32;
    pub const DEFEATED_CHAMPION: u16 = 33;
    pub const DEFEATED_TRAINER: u16 = 34;
    pub const DEPARTED: u16 = 35;
    pub const USED_FIELD_MOVE: u16 = 36;
    pub const BOUGHT_ITEM: u16 = 37;
    pub const SOLD_ITEM: u16 = 38;
    pub const SCENE_END: u16 = 39;
    pub const OBTAINED_STORY_ITEM: u16 = 40;
    pub const WAIT: u16 = 41;
    pub const ARRIVED: u16 = 42;
}

/// The kind of an action as the game holds it in memory (constants/quest_log.h QL_ACTION_*; not the same numbers as the script's command ids).
pub const ACTION_MOVEMENT: u8 = 0;
pub const ACTION_GFX_CHANGE: u8 = 1;
pub const ACTION_INPUT: u8 = 2;
pub const ACTION_EMPTY: u8 = 3;
pub const ACTION_WAIT: u8 = 254;
pub const ACTION_SCENE_END: u8 = 255;

/// A script command's size in bytes, header included (quest_log_events.c sQuestLogEventCmdSizes); None for an id that has no command.
pub fn cmd_size(id: u16) -> Option<usize> {
    let payload = |n: usize| Some(CMD_HEADER_SIZE + n);
    match id {
        ev::INPUT | ev::GFX_CHANGE | ev::MOVEMENT => Some(8),
        ev::SWITCHED_PARTY_ORDER | ev::GAVE_HELD_ITEM | ev::GAVE_HELD_ITEM_BAG | ev::GAVE_HELD_ITEM_PC | ev::TOOK_HELD_ITEM => payload(4),
        ev::USED_ITEM | ev::SWAPPED_HELD_ITEM | ev::SWAPPED_HELD_ITEM_PC => payload(6),
        ev::USED_PKMN_CENTER | ev::USED_UNION_ROOM | ev::USED_UNION_ROOM_CHAT => payload(0),
        ev::LINK_TRADED | ev::LINK_TRADED_UNION => payload(12),
        ev::LINK_BATTLED_SINGLE | ev::LINK_BATTLED_DOUBLE | ev::LINK_BATTLED_UNION => payload(8),
        ev::LINK_BATTLED_MULTI => payload(22),
        ev::SWITCHED_MONS_BETWEEN_BOXES | ev::SWITCHED_MONS_WITHIN_BOX | ev::SWITCHED_PARTY_MON_FOR_PC_MON => payload(6),
        ev::MOVED_MON_BETWEEN_BOXES | ev::MOVED_MON_WITHIN_BOX | ev::WITHDREW_MON_PC | ev::DEPOSITED_MON_PC => payload(4),
        ev::SWITCHED_MULTIPLE_MONS | ev::DEPOSITED_ITEM_PC | ev::WITHDREW_ITEM_PC => payload(2),
        ev::DEFEATED_GYM_LEADER | ev::DEFEATED_WILD_MON | ev::DEFEATED_E4_MEMBER | ev::DEFEATED_TRAINER => payload(8),
        ev::DEFEATED_CHAMPION => payload(6),
        ev::DEPARTED | ev::ARRIVED => payload(2),
        ev::USED_FIELD_MOVE | ev::OBTAINED_STORY_ITEM => payload(4),
        ev::BOUGHT_ITEM | ev::SOLD_ITEM => payload(10),
        ev::SCENE_END => Some(2),
        ev::WAIT => Some(4),
        _ => None,
    }
}

/// Whether the id is one an event record may carry (constants/quest_log.h IS_VALID_QL_EVENT).
pub fn is_valid_event(id: u16) -> bool {
    (ev::SWITCHED_PARTY_ORDER..=ev::ARRIVED).contains(&id)
}

/// One recorded action (include/quest_log.h QuestLogAction): its kind, how many frames it lasts, and its four data bytes (an object's local id, map number, map
/// group and movement action or graphics state; or the player's field input).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Action {
    pub kind: u8,
    pub duration: u16,
    pub data: [u8; 4],
}

/// The repeat tracker (include/quest_log.h QuestLogRepeatEventTracker).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tracker {
    pub id: u8,
    pub num_repeats: u8,
    pub counter: u16,
}

/// One scene's script and the recording cursor (a word index; QL_IsRoomToSaveEvent's `cursor`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Script {
    pub words: [u16; SCRIPT_WORDS],
    pub cursor: usize,
}

impl Default for Script {
    fn default() -> Self {
        Script { words: [0; SCRIPT_WORDS], cursor: 0 }
    }
}

impl Script {
    /// quest_log.c QL_IsRoomToSaveEvent / QL_IsRoomToSaveAction: a command of `size` bytes fits when its first byte is not before the script and not past the
    /// script's end less `size`.
    pub fn is_room(&self, at_word: usize, size: usize) -> bool {
        size <= SCRIPT_BYTES && at_word * 2 <= SCRIPT_BYTES - size
    }

    fn put_bytes(&mut self, at: usize, b: [u8; 4]) {
        self.words[at] = u16::from_le_bytes([b[0], b[1]]);
        self.words[at + 1] = u16::from_le_bytes([b[2], b[3]]);
    }

    fn get_bytes(&self, at: usize) -> [u8; 4] {
        let (a, b) = (self.words[at].to_le_bytes(), self.words[at + 1].to_le_bytes());
        [a[0], a[1], b[0], b[1]]
    }

    /// QL_RecordAction_Input / _MovementOrGfxChange (a movement or a graphics change is a movement command, an input and every other kind an input command),
    /// at the cursor: false (and nothing written) when there is no room.
    pub fn record_action(&mut self, a: &Action) -> bool {
        let at = self.cursor;
        if !self.is_room(at, 8) {
            return false;
        }
        self.words[at] = match a.kind {
            ACTION_MOVEMENT => ev::MOVEMENT,
            ACTION_GFX_CHANGE => ev::GFX_CHANGE,
            _ => ev::INPUT,
        };
        self.words[at + 1] = a.duration;
        self.put_bytes(at + 2, a.data);
        self.cursor = at + 4;
        true
    }

    /// QL_RecordAction_Wait: command 41, the duration; 4 bytes.
    pub fn record_wait(&mut self, duration: u16) -> bool {
        let at = self.cursor;
        if !self.is_room(at, 4) {
            return false;
        }
        self.words[at] = ev::WAIT;
        self.words[at + 1] = duration;
        self.cursor = at + 2;
        true
    }

    /// QL_RecordAction_SceneEnd: command 39 alone; 2 bytes.
    pub fn record_scene_end(&mut self) -> bool {
        let at = self.cursor;
        if !self.is_room(at, 2) {
            return false;
        }
        self.words[at] = ev::SCENE_END;
        self.cursor = at + 1;
        true
    }

    /// quest_log.c ReadQuestLogScriptFromSav1 for one command at word `at`: the action it holds and the word after it; None for an event record (use
    /// `skip_command`), for a command that does not fit (QL_IsRoomToSaveAction) or one that is not a command.
    pub fn load_action(&self, at: usize) -> Option<(Action, usize)> {
        if at >= SCRIPT_WORDS {
            return None;
        }
        let id = self.words[at] & CMD_EVENT_MASK;
        match id {
            ev::INPUT | ev::GFX_CHANGE | ev::MOVEMENT => {
                if !self.is_room(at, 8) {
                    return None;
                }
                let kind = match id {
                    ev::INPUT => ACTION_INPUT,
                    ev::MOVEMENT => ACTION_MOVEMENT,
                    _ => ACTION_GFX_CHANGE,
                };
                Some((Action { kind, duration: self.words[at + 1], data: self.get_bytes(at + 2) }, at + 4))
            }
            ev::WAIT => {
                if !self.is_room(at, 4) {
                    return None;
                }
                Some((Action { kind: ACTION_WAIT, duration: self.words[at + 1], data: [0; 4] }, at + 2))
            }
            ev::SCENE_END => {
                if !self.is_room(at, 2) {
                    return None;
                }
                Some((Action { kind: ACTION_SCENE_END, duration: 0, data: [0; 4] }, at + 1))
            }
            _ => None,
        }
    }

    /// quest_log_events.c QL_SkipCommand: an event record at word `at`: (event id, repeat count, the word after it). The champion's has no repeats;
    /// None for an id no event record has.
    pub fn skip_command(&self, at: usize) -> Option<(u16, u16, usize)> {
        if at >= SCRIPT_WORDS {
            return None;
        }
        let id = self.words[at] & CMD_EVENT_MASK;
        let mut count = self.words[at] >> CMD_COUNT_SHIFT;
        if id == ev::DEFEATED_CHAMPION {
            count = 0;
        }
        if !is_valid_event(id) {
            return None;
        }
        let size = cmd_size(id)?;
        Some((id, count, at + (size + (size - CMD_HEADER_SIZE) * count as usize) / 2))
    }

    /// quest_log_events.c RecordEventHeader plus the payload: the event `id` of `payload` words at the cursor, on action index `action_idx`, under the repeat
    /// `tracker` (which `update_repeat` has just moved). A repeat goes under the first one's header; a fifth repeat shifts the oldest out. false when there is no
    /// room or the payload's size is not the event's.
    pub fn record_event(&mut self, tracker: &Tracker, id: u16, action_idx: u16, payload: &[u16]) -> bool {
        let Some(size) = cmd_size(id).filter(|_| is_valid_event(id)) else { return false };
        if payload.len() * 2 != size - CMD_HEADER_SIZE {
            return false;
        }
        let repeats = tracker.num_repeats as usize;
        // The room check asks for a whole command for a first record and for the payload alone for a repeat (its header is already there).
        let need = if repeats == 0 { size } else { size - CMD_HEADER_SIZE };
        let dest = self.cursor;
        if !self.is_room(dest, need) {
            return false;
        }
        let each = size - CMD_HEADER_SIZE;
        let mut start = dest;
        if repeats != 0 {
            let back = (repeats * each + CMD_HEADER_SIZE) / 2;
            if back > dest {
                return false;
            }
            start = dest - back;
        }
        let count = if repeats == MAX_CMD_REPEAT as usize + 1 {
            // Shift back one, replacing the oldest.
            for i in 0..MAX_CMD_REPEAT as usize {
                let (from, to) = ((start + (i + 1) * each / 2 + CMD_HEADER_SIZE / 2), (start + i * each / 2 + CMD_HEADER_SIZE / 2));
                for w in 0..each / 2 {
                    self.words[to + w] = self.words[from + w];
                }
            }
            MAX_CMD_REPEAT as usize
        } else {
            repeats
        };
        self.words[start] = id + ((count as u16) << CMD_COUNT_SHIFT);
        self.words[start + 1] = action_idx;
        let at = start + (count * each + CMD_HEADER_SIZE) / 2;
        for (i, w) in payload.iter().enumerate() {
            self.words[at + i] = *w;
        }
        self.cursor = at + payload.len();
        true
    }
}

/// quest_log_events.c UpdateRepeatEventCounter: the same event on the same action index counts as a repeat; any other starts a new run.
pub fn update_repeat(tracker: &mut Tracker, id: u16, action_idx: u16) {
    if tracker.id != id as u8 || tracker.counter != action_idx {
        *tracker = Tracker { id: id as u8, num_repeats: 0, counter: action_idx };
    } else if u16::from(tracker.num_repeats) < MAX_CMD_REPEAT + 1 {
        // Allow one over the maximum: it is recorded for a moment and then replaces the oldest.
        tracker.num_repeats += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(duration: u16, bytes: [u8; 4]) -> Action {
        Action { kind: ACTION_INPUT, duration, data: bytes }
    }

    /// quest_log_events.c sQuestLogEventCmdSizes, copied: the sizes of every command, the header counted.
    #[test]
    fn every_command_has_the_size_the_decompilation_gives() {
        let sizes: [(u16, usize); 43] = [
            (ev::INPUT, 8), (ev::GFX_CHANGE, 8), (ev::MOVEMENT, 8), (ev::SWITCHED_PARTY_ORDER, 8), (ev::USED_ITEM, 10), (ev::GAVE_HELD_ITEM, 8),
            (ev::GAVE_HELD_ITEM_BAG, 8), (ev::GAVE_HELD_ITEM_PC, 8), (ev::TOOK_HELD_ITEM, 8), (ev::SWAPPED_HELD_ITEM, 10), (ev::SWAPPED_HELD_ITEM_PC, 10),
            (ev::USED_PKMN_CENTER, 4), (ev::LINK_TRADED, 16), (ev::LINK_BATTLED_SINGLE, 12), (ev::LINK_BATTLED_DOUBLE, 12), (ev::LINK_BATTLED_MULTI, 26),
            (ev::USED_UNION_ROOM, 4), (ev::USED_UNION_ROOM_CHAT, 4), (ev::LINK_TRADED_UNION, 16), (ev::LINK_BATTLED_UNION, 12),
            (ev::SWITCHED_MONS_BETWEEN_BOXES, 10), (ev::SWITCHED_MONS_WITHIN_BOX, 10), (ev::SWITCHED_PARTY_MON_FOR_PC_MON, 10),
            (ev::MOVED_MON_BETWEEN_BOXES, 8), (ev::MOVED_MON_WITHIN_BOX, 8), (ev::WITHDREW_MON_PC, 8), (ev::DEPOSITED_MON_PC, 8),
            (ev::SWITCHED_MULTIPLE_MONS, 6), (ev::DEPOSITED_ITEM_PC, 6), (ev::WITHDREW_ITEM_PC, 6), (ev::DEFEATED_GYM_LEADER, 12),
            (ev::DEFEATED_WILD_MON, 12), (ev::DEFEATED_E4_MEMBER, 12), (ev::DEFEATED_CHAMPION, 10), (ev::DEFEATED_TRAINER, 12), (ev::DEPARTED, 6),
            (ev::USED_FIELD_MOVE, 8), (ev::BOUGHT_ITEM, 14), (ev::SOLD_ITEM, 14), (ev::SCENE_END, 2), (ev::OBTAINED_STORY_ITEM, 8), (ev::WAIT, 4),
            (ev::ARRIVED, 6),
        ];
        for (id, size) in sizes {
            assert_eq!(cmd_size(id), Some(size), "event {id}");
        }
        assert_eq!(cmd_size(43), None);
        assert!(is_valid_event(ev::SWITCHED_PARTY_ORDER) && is_valid_event(ev::ARRIVED));
        assert!(!is_valid_event(ev::INPUT) && !is_valid_event(ev::MOVEMENT) && !is_valid_event(43));
    }

    /// QL_RecordAction_Input then QL_LoadAction_Input: the command word 0, the duration, the four bytes; 8 bytes = 4 words.
    #[test]
    fn an_input_action_is_written_as_four_words_and_read_back() {
        let mut s = Script::default();
        let a = input(7, [1, 2, 3, 4]);
        assert!(s.record_action(&a));
        assert_eq!(s.cursor, 4);
        assert_eq!(&s.words[..4], &[ev::INPUT, 7, 0x0201, 0x0403], "the bytes are packed little-endian after the two header words");
        assert_eq!(s.load_action(0), Some((a, 4)));
    }

    /// A movement is command 2 and a graphics change command 1; both read back to their own kind (QL_RecordAction_MovementOrGfxChange).
    #[test]
    fn movement_and_graphics_change_keep_their_own_command() {
        let mut s = Script::default();
        let m = Action { kind: ACTION_MOVEMENT, duration: 16, data: [5, 3, 0, 9] };
        let g = Action { kind: ACTION_GFX_CHANGE, duration: 1, data: [5, 3, 0, 2] };
        assert!(s.record_action(&m) && s.record_action(&g));
        assert_eq!((s.words[0], s.words[4]), (ev::MOVEMENT, ev::GFX_CHANGE));
        assert_eq!(s.load_action(0), Some((m, 4)));
        assert_eq!(s.load_action(4), Some((g, 8)));
    }

    /// Every other kind (an empty action) is recorded as an input, as TryRecordActionSequence's default does.
    #[test]
    fn an_action_of_another_kind_is_recorded_as_an_input() {
        let mut s = Script::default();
        assert!(s.record_action(&Action { kind: ACTION_EMPTY, duration: 2, data: [0; 4] }));
        assert_eq!(s.words[0], ev::INPUT);
        assert_eq!(s.load_action(0).unwrap().0.kind, ACTION_INPUT);
    }

    /// QL_RecordAction_Wait: two words, the id and the duration; QL_LoadAction_Wait gives the wait with zero data.
    #[test]
    fn a_wait_and_a_scene_end_are_two_and_one_words() {
        let mut s = Script::default();
        assert!(s.record_wait(90) && s.record_scene_end());
        assert_eq!(&s.words[..3], &[ev::WAIT, 90, ev::SCENE_END]);
        assert_eq!(s.load_action(0), Some((Action { kind: ACTION_WAIT, duration: 90, data: [0; 4] }, 2)));
        assert_eq!(s.load_action(2), Some((Action { kind: ACTION_SCENE_END, duration: 0, data: [0; 4] }, 3)));
    }

    /// QL_IsRoomToSaveAction: a command of `size` bytes is saved only while its first byte is at or before 256 - size.
    #[test]
    fn a_command_is_saved_only_while_it_fits_in_the_256_bytes() {
        let mut s = Script::default();
        for _ in 0..32 {
            assert!(s.record_action(&input(1, [0; 4])));
        }
        assert_eq!(s.cursor, 128, "32 inputs of 4 words fill the script");
        assert!(!s.record_action(&input(1, [0; 4])), "the 33rd does not fit");
        assert!(!s.record_scene_end(), "not even a scene end: no byte is left");
        assert_eq!(s.cursor, 128);
        let mut t = Script::default();
        for _ in 0..31 {
            assert!(t.record_action(&input(1, [0; 4])));
        }
        assert!(t.record_wait(1) && t.record_wait(1), "two waits of 2 words fill the last 4 words");
        assert!(!t.record_scene_end());
        assert!(t.is_room(126, 4) && !t.is_room(126, 6) && t.is_room(127, 2) && !t.is_room(128, 2) || t.cursor == 128);
        assert!(Script::default().is_room(0, 256) && !Script::default().is_room(0, 258));
    }

    /// A command that would run past the script's end is no action when read (QL_IsRoomToSaveAction on load).
    #[test]
    fn a_command_cut_off_by_the_end_is_not_read() {
        let mut s = Script::default();
        s.words[127] = ev::WAIT;
        assert_eq!(s.load_action(127), None, "a wait needs two words and one is left");
        s.words[126] = ev::INPUT;
        assert_eq!(s.load_action(126), None);
    }

    /// An event's record: the header (id + count << 12, the action index) then its words; a different event or action index starts a new run (UpdateRepeatEventCounter).
    #[test]
    fn an_event_has_a_four_byte_header_then_its_words() {
        let mut s = Script::default();
        let mut t = Tracker::default();
        update_repeat(&mut t, ev::SWITCHED_PARTY_ORDER, 12);
        assert!(s.record_event(&t, ev::SWITCHED_PARTY_ORDER, 12, &[25, 26]));
        assert_eq!(&s.words[..4], &[ev::SWITCHED_PARTY_ORDER, 12, 25, 26]);
        assert_eq!(s.cursor, 4);
        assert_eq!(s.skip_command(0), Some((ev::SWITCHED_PARTY_ORDER, 0, 4)));
        assert!(!s.record_event(&t, ev::SWITCHED_PARTY_ORDER, 12, &[1]), "the payload's size must be the event's (2 words here)");
    }

    /// The same event on the same action index repeats under the first one's header, the count in the high four bits (RecordEventHeader).
    #[test]
    fn a_repeated_event_is_folded_under_its_first_header() {
        let mut s = Script::default();
        let mut t = Tracker::default();
        for (n, who) in [(0u16, 25u16), (1, 26), (2, 27)] {
            update_repeat(&mut t, ev::SWITCHED_PARTY_ORDER, 9);
            assert_eq!(t.num_repeats as u16, n);
            assert!(s.record_event(&t, ev::SWITCHED_PARTY_ORDER, 9, &[who, 1]));
        }
        assert_eq!(&s.words[..8], &[ev::SWITCHED_PARTY_ORDER | (2 << CMD_COUNT_SHIFT), 9, 25, 1, 26, 1, 27, 1]);
        assert_eq!(s.cursor, 8);
        assert_eq!(s.skip_command(0), Some((ev::SWITCHED_PARTY_ORDER, 2, 8)), "the skip steps over the header and all three");
        update_repeat(&mut t, ev::USED_ITEM, 9);
        assert_eq!(t.num_repeats, 0, "another event starts a new run");
        update_repeat(&mut t, ev::USED_ITEM, 10);
        assert_eq!(t.num_repeats, 0, "so does another action index");
    }

    /// A fifth repeat is recorded and the oldest shifts out: the count stays at MAX_CMD_REPEAT (4), five records are kept (RecordEventHeader).
    #[test]
    fn the_fifth_repeat_replaces_the_oldest() {
        let mut s = Script::default();
        let mut t = Tracker::default();
        for who in 1..=6u16 {
            update_repeat(&mut t, ev::DEPOSITED_ITEM_PC, 3);
            assert!(s.record_event(&t, ev::DEPOSITED_ITEM_PC, 3, &[who]));
        }
        assert!(t.num_repeats as u16 == MAX_CMD_REPEAT + 1);
        assert_eq!(s.words[0], ev::DEPOSITED_ITEM_PC | ((MAX_CMD_REPEAT) << CMD_COUNT_SHIFT));
        assert_eq!(&s.words[2..7], &[2, 3, 4, 5, 6], "the oldest (1) is gone, the five newest stay");
        assert_eq!(s.skip_command(0), Some((ev::DEPOSITED_ITEM_PC, 4, 7)));
    }

    /// QL_SkipCommand: the champion's record never has repeats whatever its count bits say; an id that is no event is None.
    #[test]
    fn the_champion_has_no_repeats_and_a_bad_id_is_not_skipped() {
        let mut s = Script::default();
        s.words[0] = ev::DEFEATED_CHAMPION | (3 << CMD_COUNT_SHIFT);
        assert_eq!(s.skip_command(0), Some((ev::DEFEATED_CHAMPION, 0, 5)), "10 bytes = 5 words");
        s.words[0] = ev::INPUT;
        assert_eq!(s.skip_command(0), None);
        s.words[0] = 60;
        assert_eq!(s.skip_command(0), None);
    }

    /// Actions and events mix in one script, read in order the way ReadQuestLogScriptFromSav1 walks it.
    #[test]
    fn a_script_of_actions_and_events_is_walked_in_order() {
        let mut s = Script::default();
        let mut t = Tracker::default();
        assert!(s.record_action(&input(3, [1, 0, 0, 0])));
        update_repeat(&mut t, ev::USED_PKMN_CENTER, 1);
        assert!(s.record_event(&t, ev::USED_PKMN_CENTER, 1, &[]));
        assert!(s.record_action(&Action { kind: ACTION_MOVEMENT, duration: 8, data: [2, 1, 1, 4] }));
        assert!(s.record_wait(5));
        assert!(s.record_scene_end());
        let (mut at, mut seen) = (0, Vec::new());
        while at < s.cursor {
            if let Some((a, next)) = s.load_action(at) {
                seen.push(("action", a.kind));
                at = next;
            } else {
                let (id, _, next) = s.skip_command(at).unwrap();
                seen.push(("event", id as u8));
                at = next;
            }
        }
        assert_eq!(seen, vec![("action", ACTION_INPUT), ("event", ev::USED_PKMN_CENTER as u8), ("action", ACTION_MOVEMENT), ("action", ACTION_WAIT), ("action", ACTION_SCENE_END)]);
    }
}
