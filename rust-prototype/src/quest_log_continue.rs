//! The Continue path of the quest log (slice 5c): what plays between "Continue" and the field. `Continue::begin` takes the save's scenes; the game then asks it, one frame
//! at a time, what to do: which scene to put the player in, which step or key the recording says he takes this frame, which sentence goes up or comes down, when to fade, and
//! when the real save takes over for the saved-game scene. It joins the recap (A, B, the header number), the replay of the scene's actions (slice 3) and the sentences
//! (slice 4) and does nothing the game would have to be running for: no field, no windows, no fade of its own. A save with no scenes gives `None` and the game goes straight
//! to the field as it does today.
use crate::quest_log::{self as ql, Script};
use crate::quest_log_book::QuestLogBook;
use crate::quest_log_more::{sentence_more, NamesMore};
use crate::quest_log_play::{read_script, Loaded, Loaded1, Playback, Player};
use crate::quest_log_recap::{Button, Phase, Recap};
use crate::quest_log_record::Scene;
use crate::quest_log_sentences::sentence;
use crate::quest_log_text::visible_chars;

/// One sentence of a scene, ready: the action it comes at, and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    action_idx: u16,
    id: u16,
    words: Vec<u16>,
    counter: u16,
}

/// What the game does this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// The top bar's line ("Previously on your quest..." and the number).
    pub header: String,
    /// The movement the player starts this frame (FireRed's movement id), if any.
    pub player_movement: Option<u8>,
    /// The picture change the player makes this frame, if any.
    pub player_gfx: Option<u8>,
    /// The recorded field input this frame (the keys the player "presses").
    pub field_input: u32,
    /// A sentence goes up in the description window.
    pub show: Option<String>,
    /// The description window closes.
    pub close_text: bool,
    /// The field holds (a sentence is up).
    pub locked: bool,
    /// The screen fades out now: `Some(false)` to the next scene, `Some(true)` for the end of the recap (B). The game calls `faded_out` when the fade is done.
    pub fade_out: Option<bool>,
}

/// The place a scene begins, for the game to put the player there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The game's name for the map the scene begins on (empty when the save did not say).
    pub map: String,
    pub map_group: u8,
    pub map_num: u8,
    pub warp_id: u8,
    pub x: i16,
    pub y: i16,
    /// Begun by a warp (the warp exit plays) rather than standing (fade in from black).
    pub by_warp: bool,
}

/// The recap and the scene under way.
#[derive(Clone, Debug)]
pub struct Continue {
    recap: Recap,
    scenes: Vec<Scene>,
    maps: Vec<String>,
    player: Player,
    playback: Playback,
    lines: Vec<Line>,
    next: usize,
    fade_asked: bool,
}

/// Which sentence an event record is: `sentence` for the first parts, `sentence_more` for the rest.
fn line_text<N: NamesMore>(id: u16, words: &[u16], counter: u16, names: &N) -> Option<String> {
    sentence(id, words, counter, names).or_else(|| sentence_more(id, words, names))
}

/// The sentences of a script, in order: each event record shows once for itself and once for each repeat; the champion's one record shows three lines.
fn lines_of(script: &Script, loaded: &Loaded) -> Vec<Line> {
    let mut out = Vec::new();
    for &at in &loaded.events {
        let Some((id, count, _)) = script.skip_command(at) else { continue };
        let Some(size) = ql::cmd_size(id) else { continue };
        let action_idx = script.words[at + 1];
        let each_words = (size - ql::CMD_HEADER_SIZE) / 2;
        let shown = if id == ql::ev::DEFEATED_CHAMPION { 3 } else { count as usize + 1 };
        for k in 0..shown {
            let from = at + 2 + if id == ql::ev::DEFEATED_CHAMPION { 0 } else { k * each_words };
            let to = from + each_words;
            if to > script.words.len() {
                break;
            }
            out.push(Line { action_idx, id, words: script.words[from..to].to_vec(), counter: k as u16 });
        }
    }
    out
}

impl Continue {
    /// Continue with the save's scenes: none means no recap.
    pub fn begin(book: &QuestLogBook) -> Option<Continue> {
        let scenes = book.playback();
        let recap = Recap::begin(scenes.len() as u8)?;
        let mut c = Continue { recap, scenes, maps: book.maps(), player: Player::default(), playback: Playback::default(), lines: Vec::new(), next: 0, fade_asked: false };
        c.load_scene();
        Some(c)
    }

    fn load_scene(&mut self) {
        if let Phase::Scene(n) = self.recap.phase() {
            let script = &self.scenes[n as usize].script;
            let loaded = read_script(script);
            self.lines = lines_of(script, &loaded);
            self.player = Player::start(loaded.actions);
            self.playback = Playback::default();
            self.next = 0;
            self.fade_asked = false;
        }
    }

    pub fn phase(&self) -> Phase {
        self.recap.phase()
    }

    /// Where the current scene begins; None in the final scene (the real save's own place).
    pub fn place(&self) -> Option<Place> {
        match self.recap.phase() {
            Phase::Scene(n) => {
                let s = &self.scenes[n as usize];
                Some(Place { map: self.maps.get(n as usize).cloned().unwrap_or_default(), map_group: s.map_group, map_num: s.map_num, warp_id: s.warp_id, x: s.x, y: s.y, by_warp: s.start_type == crate::quest_log_record::START_WARP })
            }
            Phase::Final => None,
        }
    }

    /// The scenes a B press plays through unseen so their flags settle (their numbers, oldest first).
    pub fn scenes_to_run_through(&self) -> Vec<u8> {
        self.recap.scenes_to_run_through()
    }

    /// The fade the game started is over: the next scene loads, or the final scene begins.
    pub fn faded_out(&mut self) {
        self.recap.faded_out();
        self.load_scene();
    }

    /// The final scene's saved line (None when B cut the recap).
    pub fn saved_line(&self, player: &str, map_name: &str) -> Option<String> {
        self.recap.saved_line(player, map_name)
    }

    /// Whether the map name pops up after the recap (B cut it).
    pub fn shows_map_name_popup(&self) -> bool {
        self.recap.shows_map_name_popup()
    }

    /// One frame of a scene: `button` is A or B pressed this frame, if any. In the final scene nothing plays (the game shows the saved line).
    pub fn tick<N: NamesMore>(&mut self, button: Option<Button>, names: &N) -> Frame {
        let mut f = Frame { header: self.recap.header(), ..Frame::default() };
        if self.recap.phase() == Phase::Final {
            return f;
        }
        if let Some(b) = button {
            self.recap.press(b);
        }
        if self.recap.end() != crate::quest_log_recap::End::None {
            if !self.fade_asked {
                self.fade_asked = true;
                f.fade_out = Some(self.recap.end() == crate::quest_log_recap::End::Finish);
            }
            return f;
        }
        // The actions go on unless a sentence holds the field.
        self.player.try_run(self.playback.state == 1);
        f.player_movement = self.player.take_movement(0);
        f.player_gfx = self.player.take_gfx();
        f.field_input = self.player.field_input;
        // The next sentence is offered when the replay has reached the action it was recorded at.
        let offered = self.lines.get(self.next).filter(|l| self.player.cur >= l.action_idx as usize).and_then(|l| {
            let text = line_text(l.id, &l.words, l.counter, names);
            match text {
                Some(t) => Some((t.clone(), Loaded1 { chars: visible_chars(&t), first_of_run: true })),
                None => None,
            }
        });
        // A line no sentence is made for is passed over.
        if offered.is_none() && self.lines.get(self.next).is_some_and(|l| self.player.cur >= l.action_idx as usize) {
            self.next += 1;
        }
        let tick = self.playback.play_current(offered.as_ref().map(|o| o.1));
        f.close_text = tick.close_window;
        f.locked = tick.lock || self.playback.state == 1;
        if tick.draw {
            f.show = offered.map(|o| o.0);
            self.next += 1;
        }
        let stopped = self.player.state == crate::quest_log_record::STATE_STOPPED;
        if self.playback.scene_is_over(stopped, self.next < self.lines.len()) {
            self.recap.script_ran_out();
            self.fade_asked = true;
            f.fade_out = Some(false);
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_log::{update_repeat, Tracker};
    use crate::quest_log_more::Pocket;
    use crate::quest_log_record::{Facing, Recorder};
    use crate::quest_log_sentences::Names;

    struct N;
    impl Names for N {
        fn species(&self, _: u16) -> String {
            "BULBASAUR".into()
        }
        fn item(&self, _: u16) -> String {
            "POTION".into()
        }
        fn map_section(&self, _: u8) -> String {
            "PALLET TOWN".into()
        }
        fn trainer(&self, _: u16) -> String {
            String::new()
        }
        fn trainer_is_rival(&self, _: u16) -> bool {
            false
        }
        fn player(&self) -> String {
            "RED".into()
        }
        fn rival(&self) -> String {
            "GARY".into()
        }
    }
    impl NamesMore for N {
        fn box_name(&self, id: u8) -> String {
            crate::core::PokemonStorage::default().name(id as usize).to_string()
        }
        fn pocket(&self, _: u16) -> Pocket {
            Pocket::Items
        }
        fn is_escape_rope(&self, _: u16) -> bool {
            false
        }
        fn is_hm(&self, _: u16) -> bool {
            false
        }
        fn tm_move(&self, _: u16) -> String {
            String::new()
        }
        fn move_name(&self, _: u16) -> String {
            String::new()
        }
        fn gym_badge_of(&self, _: u8) -> Option<usize> {
            None
        }
        fn has_badge(&self, _: usize) -> bool {
            false
        }
        fn is_pallet_town(&self, _: u8) -> bool {
            true
        }
    }

    /// A scene of: a step, a wait, the Center event, and the end.
    fn scene_with_center(start_type: u8) -> Scene {
        let mut rec = Recorder::start(Facing::South, 0);
        rec.record_player_step(0x10, false);
        rec.delay = 2;
        rec.try_record_sequence();
        let mut t = Tracker::default();
        update_repeat(&mut t, ql::ev::USED_PKMN_CENTER, rec.cur as u16);
        assert!(rec.script.record_event(&t, ql::ev::USED_PKMN_CENTER, rec.cur as u16, &[]));
        rec.record_player_step(0x11, false);
        rec.finish();
        Scene { start_type, map_group: 3, map_num: 0, warp_id: 0xFF, x: 6, y: 8, script: rec.script }
    }

    fn book(n: usize) -> QuestLogBook {
        let mut b = QuestLogBook::default();
        for i in 0..n {
            let mut s = scene_with_center(if i == 1 { 2 } else { 1 });
            s.x += i as i16;
            b.keep(&s);
        }
        b
    }

    /// Runs frames until the scene asks to fade; returns the frames.
    fn run_scene(c: &mut Continue) -> Vec<Frame> {
        let mut out = Vec::new();
        for _ in 0..2000 {
            let f = c.tick(None, &N);
            let done = f.fade_out.is_some();
            out.push(f);
            if done {
                break;
            }
        }
        out
    }

    #[test]
    fn a_save_with_no_scenes_goes_straight_to_the_field() {
        assert!(Continue::begin(&QuestLogBook::default()).is_none());
        assert!(Continue::begin(&book(1)).is_some());
    }

    #[test]
    fn the_first_scene_names_its_place_and_how_it_begins() {
        let c = Continue::begin(&book(2)).unwrap();
        let p = c.place().unwrap();
        assert_eq!((p.map_group, p.x, p.y, p.by_warp), (3, 6, 8, false));
        assert_eq!(p.map, "", "a scene whose map the save did not name has none");
        let mut named = book(1);
        named.set_last_map("pallet");
        assert_eq!(Continue::begin(&named).unwrap().place().unwrap().map, "pallet");
    }

    #[test]
    fn a_scene_plays_its_steps_says_its_sentence_and_ends_by_itself() {
        let mut c = Continue::begin(&book(1)).unwrap();
        let frames = run_scene(&mut c);
        let moves: Vec<u8> = frames.iter().filter_map(|f| f.player_movement).collect();
        assert!(moves.contains(&0x10) && moves.contains(&0x11), "{moves:?}");
        let said: Vec<&String> = frames.iter().filter_map(|f| f.show.as_ref()).collect();
        assert_eq!(said, [&"POK\u{e9}MON were fully restored\nat a POK\u{e9}MON CENTER.".to_string()]);
        assert!(frames.iter().any(|f| f.locked), "the field holds while the sentence is up");
        assert_eq!(frames.last().unwrap().fade_out, Some(false));
        assert_eq!(frames[0].header, "Previously on your quest\u{2026}1");
    }

    #[test]
    fn a_skips_to_the_next_scene_and_the_header_counts_down() {
        let mut c = Continue::begin(&book(2)).unwrap();
        let f = c.tick(Some(Button::A), &N);
        assert_eq!(f.fade_out, Some(false));
        assert_eq!(f.header, "Previously on your quest\u{2026}2");
        c.faded_out();
        assert_eq!(c.phase(), Phase::Scene(1));
        assert!(c.place().unwrap().by_warp, "the second scene began by a warp");
        assert_eq!(c.tick(None, &N).header, "Previously on your quest\u{2026}1");
    }

    #[test]
    fn b_ends_the_recap_and_the_final_scene_says_where_it_was_saved_unless_it_was_cut() {
        let mut c = Continue::begin(&book(3)).unwrap();
        assert_eq!(c.tick(Some(Button::B), &N).fade_out, Some(true));
        assert_eq!(c.scenes_to_run_through(), [0, 1, 2]);
        c.faded_out();
        assert_eq!(c.phase(), Phase::Final);
        assert!(c.place().is_none());
        assert_eq!(c.saved_line("RED", "PALLET TOWN"), None);
        assert!(c.shows_map_name_popup());
        let f = c.tick(None, &N);
        assert_eq!((f.show, f.player_movement, f.fade_out), (None, None, None), "nothing plays in the final scene");
    }

    #[test]
    fn running_out_of_scenes_leads_to_the_final_scene_with_its_saved_line() {
        let mut c = Continue::begin(&book(1)).unwrap();
        run_scene(&mut c);
        c.faded_out();
        assert_eq!(c.phase(), Phase::Final);
        assert_eq!(c.saved_line("RED", "PALLET TOWN").unwrap(), "And RED saved the game at this\nlocation: PALLET TOWN.");
        assert!(!c.shows_map_name_popup());
    }

    #[test]
    fn a_second_press_while_the_scene_fades_asks_for_no_second_fade() {
        let mut c = Continue::begin(&book(2)).unwrap();
        assert!(c.tick(Some(Button::A), &N).fade_out.is_some());
        assert_eq!(c.tick(Some(Button::A), &N).fade_out, None);
    }
}
