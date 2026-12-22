//! The quest log's saved scenes (slice 5b, part 1: what the save keeps). pret keeps four scenes in the save block (`questLog[4]`, each a start type, a place and a
//! 128-word script); a recording fills the next one and, once four are there, the oldest is overwritten (SortQuestLogInSav1 puts them oldest first at saving).
//! This is that, as the part of the game's `State` a save carries: it is empty for a game that has recorded nothing, writes nothing then, and an older save
//! reads as empty (THE RULE in persistence.rs). Nothing here plays or draws.
use crate::quest_log::{Script, SCENE_COUNT, SCRIPT_WORDS};
use crate::quest_log_record::{Recorder, Scene};
use crate::quest_log_snapshot::Snapshot;
use serde::{Deserialize, Serialize};

/// One kept scene, as a save writes it (the script as a list of words: a save is JSON).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedScene {
    pub start_type: u8,
    pub map_group: u8,
    pub map_num: u8,
    pub warp_id: u8,
    pub x: i16,
    pub y: i16,
    pub script: Vec<u16>,
    /// The map the scene began on (by the game's own name for it; empty in a scene whose map was not told).
    #[serde(default)]
    pub map: String,
    /// The story's flags and vars when the scene began (slice 6a); nothing in a scene recorded before it, and then a save writes nothing of it.
    #[serde(default, skip_serializing_if = "Snapshot::is_empty")]
    pub snapshot: Snapshot,
}

impl SavedScene {
    pub fn from_scene(scene: &Scene) -> SavedScene {
        SavedScene {
            start_type: scene.start_type,
            map_group: scene.map_group,
            map_num: scene.map_num,
            warp_id: scene.warp_id,
            x: scene.x,
            y: scene.y,
            script: scene.script.words.to_vec(),
            map: String::new(),
            snapshot: Snapshot::default(),
        }
    }

    /// The scene again; a script that is not 128 words (a damaged save) is cut or padded with zeros, which reads as nothing recorded.
    pub fn to_scene(&self) -> Scene {
        let mut script = Script::default();
        for (slot, word) in script.words.iter_mut().zip(self.script.iter().take(SCRIPT_WORDS)) {
            *slot = *word;
        }
        Scene { start_type: self.start_type, map_group: self.map_group, map_num: self.map_num, warp_id: self.warp_id, x: self.x, y: self.y, script }
    }
}

/// The scenes a save keeps, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestLogBook {
    pub scenes: Vec<SavedScene>,
}

impl QuestLogBook {
    /// Nothing recorded (a save then carries nothing of it).
    pub fn is_unused(&self) -> bool {
        self.scenes.is_empty()
    }

    /// How many scenes are kept (the recap's `Recap::begin` count).
    pub fn count(&self) -> u8 {
        self.scenes.len() as u8
    }

    /// Keeps a finished scene: the newest goes last, and past four the oldest goes. A scene with no start type was never started and is not kept.
    pub fn keep(&mut self, scene: &Scene) {
        if scene.start_type == 0 {
            return;
        }
        self.scenes.push(SavedScene::from_scene(scene));
        while self.scenes.len() > SCENE_COUNT {
            self.scenes.remove(0);
        }
    }

    /// Keeps what a recorder wrote, as the scene that began at `start_type` in `place` (map group, map number, warp id, x, y): its script is the recorder's own.
    pub fn keep_recording(&mut self, recorder: &Recorder, start_type: u8, place: (u8, u8, u8, i16, i16)) {
        let (map_group, map_num, warp_id, x, y) = place;
        self.keep(&Scene { start_type, map_group, map_num, warp_id, x, y, script: recorder.script.clone() });
    }

    /// Names the map the newest kept scene began on.
    pub fn set_last_map(&mut self, map: &str) {
        if let Some(last) = self.scenes.last_mut() {
            last.map = map.to_string();
        }
    }

    /// Keeps the story's state as the newest kept scene began it.
    pub fn set_last_snapshot(&mut self, snapshot: Snapshot) {
        if let Some(last) = self.scenes.last_mut() {
            last.snapshot = snapshot;
        }
    }

    /// The map each kept scene began on, oldest first (as `playback`'s scenes).
    pub fn maps(&self) -> Vec<String> {
        self.scenes.iter().map(|s| s.map.clone()).collect()
    }

    /// The kept scenes for a playback, oldest first.
    pub fn playback(&self) -> Vec<Scene> {
        self.scenes.iter().map(SavedScene::to_scene).collect()
    }

    /// Forgets every scene (a new game).
    pub fn clear(&mut self) {
        self.scenes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_log_record::Facing;

    fn scene(start: u8, x: i16) -> Scene {
        let mut s = Scene { start_type: start, map_group: 3, map_num: 0, warp_id: 0xFF, x, y: 7, script: Script::default() };
        s.script.words[0] = 0x1234;
        s.script.words[127] = 0xBEEF;
        s
    }

    #[test]
    fn a_game_that_recorded_nothing_keeps_nothing() {
        let book = QuestLogBook::default();
        assert!(book.is_unused());
        assert_eq!(book.count(), 0);
        assert!(book.playback().is_empty());
    }

    #[test]
    fn a_scene_is_kept_and_comes_back_as_it_was() {
        let mut book = QuestLogBook::default();
        book.keep(&scene(1, 5));
        assert_eq!(book.count(), 1);
        assert!(!book.is_unused());
        assert_eq!(book.playback(), vec![scene(1, 5)]);
    }

    #[test]
    fn a_kept_scene_can_be_given_its_map() {
        let mut book = QuestLogBook::default();
        book.keep(&scene(1, 5));
        book.keep(&scene(1, 6));
        book.set_last_map("pallet");
        assert_eq!(book.maps(), ["".to_string(), "pallet".to_string()]);
        let back: QuestLogBook = serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
        assert_eq!(back.maps(), book.maps());
    }

    #[test]
    fn a_scene_keeps_the_story_as_it_began_and_an_old_scene_has_none() {
        let mut book = QuestLogBook::default();
        book.keep(&scene(1, 5));
        let json = serde_json::to_string(&book).unwrap();
        assert!(!json.contains("snapshot"), "a scene with no snapshot writes none");
        book.set_last_snapshot(Snapshot { flags: vec![0x20], vars: vec![(0x4000, 2)], named: vec!["met_oak".to_string()] });
        let back: QuestLogBook = serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
        assert_eq!(back.scenes[0].snapshot.flags, vec![0x20]);
        assert_eq!(back.scenes[0].snapshot.vars, vec![(0x4000, 2)]);
        assert_eq!(back.scenes[0].snapshot.named, ["met_oak"]);
        let old: QuestLogBook = serde_json::from_str(&json).unwrap();
        assert!(old.scenes[0].snapshot.is_empty());
    }

    #[test]
    fn a_scene_never_started_is_not_kept() {
        let mut book = QuestLogBook::default();
        book.keep(&scene(0, 5));
        assert!(book.is_unused());
    }

    #[test]
    fn the_fifth_scene_pushes_the_oldest_out_and_they_stay_oldest_first() {
        let mut book = QuestLogBook::default();
        for x in 1..=5 {
            book.keep(&scene(1, x));
        }
        assert_eq!(book.count() as usize, SCENE_COUNT);
        assert_eq!(book.playback().iter().map(|s| s.x).collect::<Vec<_>>(), [2, 3, 4, 5]);
    }

    #[test]
    fn a_save_writes_and_reads_the_scenes_and_an_older_one_reads_as_empty() {
        let mut book = QuestLogBook::default();
        book.keep(&scene(2, 9));
        let json = serde_json::to_string(&book).unwrap();
        let back: QuestLogBook = serde_json::from_str(&json).unwrap();
        assert_eq!(back, book);
        let none: QuestLogBook = serde_json::from_str("{}").unwrap_or_default();
        assert!(none.is_unused());
        let short: SavedScene = serde_json::from_str(r#"{"start_type":1,"map_group":3,"map_num":0,"warp_id":0,"x":1,"y":2,"script":[7]}"#).unwrap();
        let s = short.to_scene();
        assert_eq!((s.script.words[0], s.script.words[1]), (7, 0), "a short script is padded with zeros");
    }

    #[test]
    fn a_recording_is_kept_with_its_place_and_start_type() {
        let mut rec = Recorder::start(Facing::South, 0);
        rec.record_player_step(0x10, false);
        rec.finish();
        let mut book = QuestLogBook::default();
        book.keep_recording(&rec, 1, (3, 0, 0xFF, 6, 8));
        let kept = &book.playback()[0];
        assert_eq!((kept.start_type, kept.map_group, kept.x, kept.y), (1, 3, 6, 8));
        assert_eq!(kept.script.words, rec.script.words);
    }
}
