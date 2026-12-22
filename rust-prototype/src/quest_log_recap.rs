//! The quest log's recap (pret `src/quest_log.c`: QL_HandleInput, QLogCB_Playback's end of scene, DoSceneEndTransition, QuestLog_AdvancePlayhead,
//! QuestLog_WaitFadeAndCancelPlayback, DrawPreviouslyOnQuestHeader, FieldCB2_FinalScene, Task_QuestLogScene_SavedGame, Task_WaitAtEndOfQuestLog),
//! as a plain state machine: no window, no fade, no field. Slice 5a of the quest log (design: firered-build fixer2-runs/quest-log-slice5-design.md).
//! The Continue path later asks it what comes next and draws what it answers.
use crate::quest_log_text::{expand, text, Vars};

/// How a scene ends (pret `sPlaybackControl.endMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum End {
    /// Still playing.
    #[default]
    None,
    /// A pressed: this scene fades out and the next one begins (or the final scene).
    Scene,
    /// B pressed: the whole recap is cut short.
    Finish,
}

/// A button the recap reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    A,
    B,
}

/// What the recap is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Scene `n` (counting from 0) of the saved ones.
    Scene(u8),
    /// The final scene: the real save, "And <player> saved the game at this location".
    Final,
}

impl Default for Phase {
    fn default() -> Phase {
        Phase::Scene(0)
    }
}

/// The recap of one Continue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recap {
    scenes: u8,
    phase: Phase,
    end: End,
    /// B was pressed during the recap (the final scene then shows no saved line and the map name pops up instead).
    cut_short: bool,
}

impl Recap {
    /// Continue with `scenes` saved scenes (those with a start type): none means no recap (an old save goes straight to the field).
    pub fn begin(scenes: u8) -> Option<Recap> {
        (scenes != 0).then_some(Recap { scenes: scenes.min(4), phase: Phase::Scene(0), end: End::None, cut_short: false })
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn end(&self) -> End {
        self.end
    }

    /// The number in the top bar: the scenes still to come, counting this one (4 down to 1); none in the final scene (pret `sNumScenes`).
    pub fn number(&self) -> u8 {
        match self.phase {
            Phase::Scene(n) => self.scenes - n,
            Phase::Final => 0,
        }
    }

    /// The top bar's line: "Previously on your quest…" and the number, none for the final scene (DrawPreviouslyOnQuestHeader).
    pub fn header(&self) -> String {
        let mut line = text("PreviouslyOnYourQuest").unwrap_or_default().to_string();
        if self.number() != 0 {
            line.push_str(&self.number().to_string());
        }
        line
    }

    /// A button: A ends the scene, B ends the recap. Ignored while a scene is already ending and in the final scene (QL_HandleInput).
    pub fn press(&mut self, button: Button) {
        if self.end != End::None || self.phase == Phase::Final {
            return;
        }
        match button {
            Button::A => self.end = End::Scene,
            Button::B => {
                self.end = End::Finish;
                self.cut_short = true;
            }
        }
    }

    /// The scene's script ran out with nothing left to say: it ends by itself (QLogCB_Playback).
    pub fn script_ran_out(&mut self) {
        if self.end == End::None && matches!(self.phase, Phase::Scene(_)) {
            self.end = End::Scene;
        }
    }

    /// The scenes a B press plays through unseen so their flags settle: every one from this one on (QuestLog_WaitFadeAndCancelPlayback).
    pub fn scenes_to_run_through(&self) -> Vec<u8> {
        match (self.phase, self.end) {
            (Phase::Scene(n), End::Finish) => (n..self.scenes).collect(),
            _ => Vec::new(),
        }
    }

    /// The fade out is over: the next scene begins, or the final scene after the last one or after B (QuestLog_AdvancePlayhead).
    pub fn faded_out(&mut self) {
        if let Phase::Scene(n) = self.phase {
            if self.end != End::None {
                self.phase = if self.end == End::Scene && n + 1 < self.scenes { Phase::Scene(n + 1) } else { Phase::Final };
                if self.phase == Phase::Final {
                    self.end = if self.cut_short { End::Finish } else { End::None };
                } else {
                    self.end = End::None;
                }
            }
        }
    }

    /// The final scene's line, none when B cut the recap short: "And <player> saved the game at this location: <map name>."
    pub fn saved_line(&self, player: &str, map_name: &str) -> Option<String> {
        if self.phase != Phase::Final || self.cut_short {
            return None;
        }
        let mut vars = Vars::default();
        vars.player = player.to_string();
        vars.str_var[0] = map_name.to_string();
        Some(expand(text("SavedGameAtLocation")?, &vars))
    }

    /// The map name pops up when the recap was cut short, since the saved line was not shown (Task_EndQuestLog).
    pub fn shows_map_name_popup(&self) -> bool {
        self.phase == Phase::Final && self.cut_short
    }

    /// How long the saved line stays when nobody presses A or B (Task_WaitAtEndOfQuestLog): the timer counts up to this many frames.
    pub const SAVED_LINE_FRAMES: u8 = 127;

    /// The saved line is closed by A, B, the timer, or at once after a cut-short recap; `frames` is how long it has been up.
    pub fn saved_line_done(&self, frames: u8, a_or_b: bool) -> bool {
        a_or_b || frames >= Self::SAVED_LINE_FRAMES || self.cut_short
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_with_no_scenes_has_no_recap() {
        assert_eq!(Recap::begin(0), None);
        assert!(Recap::begin(1).is_some());
    }

    #[test]
    fn the_number_counts_scenes_down_to_one_then_none_for_the_final_scene() {
        let mut r = Recap::begin(4).unwrap();
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push((r.number(), r.header()));
            r.press(Button::A);
            r.faded_out();
        }
        assert_eq!(seen.iter().map(|s| s.0).collect::<Vec<_>>(), [4, 3, 2, 1]);
        assert_eq!(seen[0].1, "Previously on your quest\u{2026}4");
        assert_eq!(r.phase(), Phase::Final);
        assert_eq!(r.number(), 0);
        assert_eq!(r.header(), "Previously on your quest\u{2026}");
    }

    #[test]
    fn a_skips_one_scene_and_input_is_ignored_while_it_fades() {
        let mut r = Recap::begin(3).unwrap();
        r.press(Button::A);
        assert_eq!(r.end(), End::Scene);
        r.press(Button::B);
        assert_eq!(r.end(), End::Scene, "a second press during the fade does nothing");
        r.faded_out();
        assert_eq!((r.phase(), r.end()), (Phase::Scene(1), End::None));
    }

    #[test]
    fn b_cuts_the_recap_and_every_remaining_scene_is_run_through() {
        let mut r = Recap::begin(4).unwrap();
        r.press(Button::A);
        r.faded_out();
        r.press(Button::B);
        assert_eq!(r.scenes_to_run_through(), [1, 2, 3]);
        r.faded_out();
        assert_eq!(r.phase(), Phase::Final);
        assert!(r.shows_map_name_popup());
        assert_eq!(r.saved_line("RED", "PALLET TOWN"), None);
        assert!(r.saved_line_done(0, false));
    }

    #[test]
    fn a_scene_that_runs_out_ends_by_itself_and_the_last_one_leads_to_the_final_scene() {
        let mut r = Recap::begin(1).unwrap();
        assert_eq!(r.scenes_to_run_through(), Vec::<u8>::new());
        r.script_ran_out();
        assert_eq!(r.end(), End::Scene);
        r.faded_out();
        assert_eq!(r.phase(), Phase::Final);
        assert!(!r.shows_map_name_popup());
    }

    #[test]
    fn the_saved_line_names_the_player_and_the_place_and_waits_for_a_key_or_127_frames() {
        let mut r = Recap::begin(1).unwrap();
        assert_eq!(r.saved_line("RED", "PALLET TOWN"), None, "not before the final scene");
        r.script_ran_out();
        r.faded_out();
        assert_eq!(r.saved_line("RED", "PALLET TOWN").unwrap(), "And RED saved the game at this\nlocation: PALLET TOWN.");
        assert!(!r.saved_line_done(126, false));
        assert!(r.saved_line_done(127, false));
        assert!(r.saved_line_done(3, true));
        r.press(Button::A);
        assert_eq!(r.phase(), Phase::Final, "buttons do not skip the final scene's line here (the wait above does)");
    }
}
