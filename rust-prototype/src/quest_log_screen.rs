//! The quest log's screen (slice 6d, part 1): the controller between the Continue driver (`quest_log_continue`) and the game's field. It does what pret's
//! `quest_log.c` does around a recap and nothing the game must be running for: it tells a `Stage` (the game) what to do, one call at a time. Before the first scene
//! the trainers' sight goes off and the player's own keys are held (QL_IsTrainerSightDisabled, the controls locked while a recording plays); each scene puts the player
//! at its place and fades in; the recorded steps and keys are handed to the stage; a sentence goes up in the description window and comes down; a scene ends in a fade
//! (A, or by itself); B runs the scenes left through unseen and cuts to the final scene. The final scene is the real save: the stage puts the real game back, fades in,
//! shows "And <player> saved the game at this location: <map>." (not after B), waits for A or B or 127 frames (Task_WaitAtEndOfQuestLog), closes it, lets the tint go
//! (16 frames, then 32 more: Task_EndQuestLog), then gives the player his keys and the trainers their sight back, and the map's name pops up if B cut the recap.
use crate::quest_log_book::QuestLogBook;
use crate::quest_log_continue::{Continue, Place};
use crate::quest_log_more::NamesMore;
use crate::quest_log_recap::{Button, Phase};

/// The frames the final scene's saved line waits for a press (Task_WaitAtEndOfQuestLog: `tTimer >= 127`).
pub const SAVED_LINE_FRAMES: u16 = 127;
/// The frames after the line closes: the screen's bars and tint go (RestoreScreenAfterPlayback, 16) and the game waits (Task_EndQuestLog, 32).
pub const TAIL_FRAMES: u16 = 16 + 32;

/// What the game gives the recap to work with.
pub trait Stage {
    /// Puts the player (and the world as the scene began) at a scene's place.
    fn put_player(&mut self, place: &Place);
    /// The recorded movement the player starts (FireRed's movement id), the picture he changes to, the keys he "presses".
    fn walk(&mut self, movement: u8);
    fn gfx(&mut self, gfx: u8);
    fn press(&mut self, input: u32);
    /// The top bar's line ("Previously on your quest..." and the number).
    fn header(&mut self, text: &str);
    /// The description window.
    fn say(&mut self, text: &str);
    fn close_say(&mut self);
    /// The field's own keys: held (true) while the recap plays, the player's again (false) at its end.
    fn hold_keys(&mut self, on: bool);
    /// Trainers see the player (true) or not (false).
    fn trainer_sight(&mut self, on: bool);
    fn fade_out(&mut self);
    fn fade_in(&mut self);
    /// A scene B cut is settled unseen, so its flags land (the scene's number, oldest first).
    fn run_through(&mut self, scene: u8);
    /// The real game takes over again at the end of the replays (the final scene is where the save was made).
    fn put_real_game_back(&mut self);
    /// The map's name where the real game stands (the saved line's `{map}`).
    fn map_name(&self) -> String;
    /// The recap is over: the map's name pops up when `popup`.
    fn finish(&mut self, popup: bool);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Fading in on a scene (or on the final one: `last`).
    FadeIn { last: bool },
    Playing,
    /// Fading out; `finish` when B cut the recap.
    FadeOut { finish: bool },
    /// The final scene's line is up (or none), counting.
    Waiting { cut: bool },
    Tail(u16),
    Done,
}

#[derive(Clone, Debug)]
pub struct Screen {
    c: Continue,
    step: Step,
    timer: u16,
    header: String,
}

impl Screen {
    /// Begins the recap of a save's scenes, or None when it has none (the game goes straight to the field).
    pub fn begin(book: &QuestLogBook, stage: &mut dyn Stage) -> Option<Screen> {
        let c = Continue::begin(book)?;
        stage.trainer_sight(false);
        stage.hold_keys(true);
        if let Some(place) = c.place() {
            stage.put_player(&place);
        }
        stage.fade_in();
        Some(Screen { c, step: Step::FadeIn { last: false }, timer: 0, header: String::new() })
    }

    /// Whether the recap is over (the real game plays on).
    pub fn is_done(&self) -> bool {
        self.step == Step::Done
    }

    /// One frame. `button`: A or B pressed this frame; `fade_done`: the fade the stage was told to start is over.
    pub fn tick<N: NamesMore>(&mut self, stage: &mut dyn Stage, button: Option<Button>, fade_done: bool, names: &N) {
        match self.step {
            Step::FadeIn { last } => {
                if fade_done {
                    if last {
                        let cut = self.c.saved_line(&names.player(), &stage.map_name()).is_none();
                        if let Some(line) = self.c.saved_line(&names.player(), &stage.map_name()) {
                            stage.say(&line);
                        }
                        self.timer = 0;
                        self.step = Step::Waiting { cut };
                    } else {
                        self.step = Step::Playing;
                    }
                }
            }
            Step::Playing => {
                let f = self.c.tick(button, names);
                if f.header != self.header {
                    stage.header(&f.header);
                    self.header = f.header.clone();
                }
                if let Some(m) = f.player_movement {
                    stage.walk(m);
                }
                if let Some(g) = f.player_gfx {
                    stage.gfx(g);
                }
                stage.press(f.field_input);
                if f.close_text {
                    stage.close_say();
                }
                if let Some(t) = &f.show {
                    stage.say(t);
                }
                if let Some(finish) = f.fade_out {
                    stage.fade_out();
                    self.step = Step::FadeOut { finish };
                }
            }
            Step::FadeOut { finish } => {
                if !fade_done {
                    return;
                }
                stage.close_say();
                if finish {
                    for n in self.c.scenes_to_run_through() {
                        stage.run_through(n);
                    }
                }
                self.c.faded_out();
                match self.c.phase() {
                    Phase::Scene(_) => {
                        if let Some(place) = self.c.place() {
                            stage.put_player(&place);
                        }
                        self.header.clear();
                        stage.fade_in();
                        self.step = Step::FadeIn { last: false };
                    }
                    Phase::Final => {
                        stage.put_real_game_back();
                        stage.fade_in();
                        self.step = Step::FadeIn { last: true };
                    }
                }
            }
            Step::Waiting { cut } => {
                if button.is_some() || self.timer >= SAVED_LINE_FRAMES || cut {
                    stage.close_say();
                    self.timer = 0;
                    self.step = Step::Tail(0);
                } else {
                    self.timer += 1;
                }
            }
            Step::Tail(n) => {
                if n + 1 < TAIL_FRAMES {
                    self.step = Step::Tail(n + 1);
                } else {
                    stage.hold_keys(false);
                    stage.trainer_sight(true);
                    stage.finish(self.c.shows_map_name_popup());
                    self.step = Step::Done;
                }
            }
            Step::Done => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_log::{self as ql, update_repeat, Tracker};
    use crate::quest_log_more::Pocket;
    use crate::quest_log_record::{Facing, Recorder, Scene};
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

    /// The calls a stage got, as words.
    #[derive(Default)]
    struct Fake {
        log: Vec<String>,
    }
    impl Stage for Fake {
        fn put_player(&mut self, p: &Place) {
            self.log.push(format!("put {},{}", p.x, p.y));
        }
        fn walk(&mut self, m: u8) {
            self.log.push(format!("walk {m:#x}"));
        }
        fn gfx(&mut self, g: u8) {
            self.log.push(format!("gfx {g}"));
        }
        fn press(&mut self, _: u32) {}
        fn header(&mut self, t: &str) {
            self.log.push(format!("header {t}"));
        }
        fn say(&mut self, t: &str) {
            self.log.push(format!("say {t}"));
        }
        fn close_say(&mut self) {
            self.log.push("close".into());
        }
        fn hold_keys(&mut self, on: bool) {
            self.log.push(format!("keys {}", if on { "held" } else { "free" }));
        }
        fn trainer_sight(&mut self, on: bool) {
            self.log.push(format!("sight {}", if on { "on" } else { "off" }));
        }
        fn fade_out(&mut self) {
            self.log.push("fade out".into());
        }
        fn fade_in(&mut self) {
            self.log.push("fade in".into());
        }
        fn run_through(&mut self, n: u8) {
            self.log.push(format!("run through {n}"));
        }
        fn put_real_game_back(&mut self) {
            self.log.push("real game".into());
        }
        fn map_name(&self) -> String {
            "PALLET TOWN".into()
        }
        fn finish(&mut self, popup: bool) {
            self.log.push(format!("finish popup={popup}"));
        }
    }

    fn scene(x: i16) -> Scene {
        let mut rec = Recorder::start(Facing::South, 0);
        rec.record_player_step(0x10, false);
        rec.delay = 2;
        rec.try_record_sequence();
        let mut t = Tracker::default();
        update_repeat(&mut t, ql::ev::USED_PKMN_CENTER, rec.cur as u16);
        assert!(rec.script.record_event(&t, ql::ev::USED_PKMN_CENTER, rec.cur as u16, &[]));
        rec.record_player_step(0x11, false);
        rec.finish();
        Scene { start_type: 1, map_group: 3, map_num: 0, warp_id: 0xFF, x, y: 8, script: rec.script }
    }

    fn book(n: usize) -> QuestLogBook {
        let mut b = QuestLogBook::default();
        for i in 0..n {
            b.keep(&scene(6 + i as i16));
        }
        b
    }

    /// Frames until the recap is done (fades are over the frame after they begin), with `button` pressed at `press_at`.
    fn run(screen: &mut Screen, stage: &mut Fake, press_at: Option<(usize, Button)>) -> usize {
        for frame in 0..5000 {
            let before = stage.log.len();
            let fades = stage.log.iter().rev().take(1).any(|l| l.starts_with("fade"));
            let button = press_at.filter(|p| p.0 == frame).map(|p| p.1);
            screen.tick(stage, button, fades && before > 0, &N);
            if screen.is_done() {
                return frame;
            }
        }
        panic!("the recap never ended: {:?}", stage.log);
    }

    fn has(log: &[String], what: &str) -> bool {
        log.iter().any(|l| l == what)
    }

    #[test]
    fn a_save_with_no_scenes_has_no_screen_and_touches_nothing() {
        let mut stage = Fake::default();
        assert!(Screen::begin(&QuestLogBook::default(), &mut stage).is_none());
        assert!(stage.log.is_empty());
    }

    #[test]
    fn the_recap_holds_the_keys_and_blinds_the_trainers_from_its_first_call_to_its_last() {
        let mut stage = Fake::default();
        let mut s = Screen::begin(&book(1), &mut stage).unwrap();
        assert_eq!(&stage.log[..4], ["sight off", "keys held", "put 6,8", "fade in"]);
        run(&mut s, &mut stage, None);
        let n = stage.log.len();
        assert_eq!(&stage.log[n - 3..], ["keys free", "sight on", "finish popup=false"]);
        assert!(!stage.log[..n - 3].iter().any(|l| l == "keys free" || l == "sight on"), "not before the end");
    }

    #[test]
    fn a_scene_hands_over_its_steps_and_its_sentence_and_ends_in_a_fade() {
        let mut stage = Fake::default();
        let mut s = Screen::begin(&book(1), &mut stage).unwrap();
        run(&mut s, &mut stage, None);
        assert!(has(&stage.log, "walk 0x10") && has(&stage.log, "walk 0x11"));
        assert!(has(&stage.log, "say POK\u{e9}MON were fully restored\nat a POK\u{e9}MON CENTER."));
        assert!(has(&stage.log, "header Previously on your quest\u{2026}1"));
        assert!(has(&stage.log, "fade out"));
    }

    #[test]
    fn the_final_scene_is_the_real_game_and_says_where_the_game_was_saved() {
        let mut stage = Fake::default();
        let mut s = Screen::begin(&book(1), &mut stage).unwrap();
        run(&mut s, &mut stage, None);
        let real = stage.log.iter().position(|l| l == "real game").expect("the real game comes back for the final scene");
        assert_eq!(stage.log[real + 1], "fade in");
        assert_eq!(stage.log[real + 2], "say And RED saved the game at this\nlocation: PALLET TOWN.");
    }

    #[test]
    fn the_saved_line_waits_a_press_or_127_frames_and_then_48_more_frames_pass_before_the_keys_come_back() {
        let mut stage = Fake::default();
        let mut s = Screen::begin(&book(1), &mut stage).unwrap();
        let ended = run(&mut s, &mut stage, None);
        let mut stage2 = Fake::default();
        let mut s2 = Screen::begin(&book(1), &mut stage2).unwrap();
        let said = {
            let mut at = 0;
            for frame in 0..5000 {
                let fades = stage2.log.last().is_some_and(|l| l.starts_with("fade"));
                s2.tick(&mut stage2, None, fades, &N);
                if stage2.log.iter().any(|l| l.starts_with("say And RED")) {
                    at = frame;
                    break;
                }
            }
            at
        };
        assert!(ended >= said + SAVED_LINE_FRAMES as usize + TAIL_FRAMES as usize - 2, "waited the whole 127 frames then the tail: {ended} vs {said}");
        let mut stage3 = Fake::default();
        let mut s3 = Screen::begin(&book(1), &mut stage3).unwrap();
        let mut pressed_at = None;
        for frame in 0..5000 {
            let fades = stage3.log.last().is_some_and(|l| l.starts_with("fade"));
            let said_now = stage3.log.iter().any(|l| l.starts_with("say And RED"));
            let b = if said_now && pressed_at.is_none() {
                pressed_at = Some(frame);
                Some(Button::A)
            } else {
                None
            };
            s3.tick(&mut stage3, b, fades, &N);
            if s3.is_done() {
                assert!(frame - pressed_at.unwrap() <= TAIL_FRAMES as usize + 1, "a press ends the wait: the tail only");
                return;
            }
        }
        panic!("never ended");
    }

    #[test]
    fn b_runs_the_scenes_left_through_cuts_to_the_final_scene_with_no_saved_line_and_a_map_name_popup() {
        let mut stage = Fake::default();
        let mut s = Screen::begin(&book(3), &mut stage).unwrap();
        run(&mut s, &mut stage, Some((3, Button::B)));
        assert!(has(&stage.log, "run through 0") && has(&stage.log, "run through 1") && has(&stage.log, "run through 2"));
        assert!(!stage.log.iter().any(|l| l.starts_with("say And")), "no saved line after B");
        assert_eq!(stage.log.last().unwrap(), "finish popup=true");
    }

    #[test]
    fn a_skips_one_scene_and_puts_the_player_at_the_next_scenes_place() {
        let mut stage = Fake::default();
        let mut s = Screen::begin(&book(2), &mut stage).unwrap();
        run(&mut s, &mut stage, Some((2, Button::A)));
        let puts: Vec<&String> = stage.log.iter().filter(|l| l.starts_with("put")).collect();
        assert_eq!(puts, ["put 6,8", "put 7,8"]);
        assert!(!stage.log.iter().any(|l| l.starts_with("run through")), "A runs nothing through");
    }
}
