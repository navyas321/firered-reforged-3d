//! The battle director (BL-2927 step W2; design BATTLE-start-end-and-whiteout.md part A). It sits between
//! the battle rules, which still resolve a turn at once, and the screen: it turns what happened into a
//! queue of timed beats (a flash, a fade, a line of text, the buttons, the return) and plays them.
//!
//! - Start (A2): two white flashes and a fade to black, the stage fades in, "A wild PIDGEY appeared!",
//!   "Go! CHARMANDER!", then the buttons. Nothing can be chosen before the buttons.
//! - Each choice: the rules' new lines one by one, then the buttons again, or the ending (A3): the last
//!   lines, then the battle returns to the field by itself (fade out, back, fade in). Esc no longer
//!   leaves a world battle; the practice battle on B keeps its own Esc and is not directed.
//! - Confirm (Space or Enter; A on a controller) skips the current line; holding it runs through. Game
//!   speed (2x, 4x) speeds the beats up. After the return, movement waits for the fade and keys held
//!   during the battle do not carry over as a step.
use super::{Preferences, battle_screen};
use bevy::prelude::*;
use std::collections::VecDeque;

/// One step of a battle's presentation.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Beat {
    /// A white flash over the screen.
    Flash,
    /// The screen fades to black (true) or back from black (false) over the given seconds.
    Fade(bool, f32),
    /// A line of battle text, shown until confirm or for LINE_SECS.
    Line(String),
    /// The buttons: the queue waits here for the player's choice.
    Choose,
    /// The battle is over: fade out, back to the field, fade in.
    Return,
}

/// How long a flash, a line and each half of the return take (seconds at 1x).
const FLASH_SECS: f32 = 0.1;
const LINE_SECS: f32 = 0.85;
const RETURN_FADE_SECS: f32 = 0.3;
/// Holding confirm runs through the lines, each shown at least this long.
const HELD_LINE_SECS: f32 = 0.12;

/// The opening (design A2): two flashes and a fade to black, the stage fades in, the opening lines,
/// then the buttons.
pub(super) fn start_beats(foe: &str, own: &str) -> Vec<Beat> {
    vec![
        Beat::Flash,
        Beat::Flash,
        Beat::Fade(true, 0.2),
        Beat::Fade(false, 0.3),
        Beat::Line(format!("A wild {} appeared!", foe.to_uppercase())),
        Beat::Line(format!("Go! {}!", own.to_uppercase())),
        Beat::Choose,
    ]
}

/// After a choice: the rules' new lines, then the buttons again, or (the battle over) the return.
pub(super) fn turn_beats(new_lines: &[String], over: bool) -> Vec<Beat> {
    let mut beats: Vec<Beat> = new_lines.iter().filter(|l| !l.trim().is_empty()).map(|l| Beat::Line(l.clone())).collect();
    beats.push(if over { Beat::Return } else { Beat::Choose });
    beats
}

/// What a step asks the game to do.
#[derive(Debug, PartialEq)]
pub(super) enum Cue {
    /// End the battle now (the screen is black): back to the field.
    LeaveBattle,
}

/// The queue and the beat being played. Pure: `step` is driven by the Bevy system and by the tests.
#[derive(Default)]
pub(super) struct Player {
    queue: VecDeque<Beat>,
    current: Option<Beat>,
    /// Seconds into the current beat.
    t: f32,
    /// Lines shown so far this battle, oldest first.
    pub shown: Vec<String>,
    /// Black over the screen (0-1) and the flash (0-1).
    pub black: f32,
    pub white: f32,
    /// The return's second half is playing (on the field: movement waits for it).
    pub fading_in: bool,
}

impl Player {
    pub fn begin(&mut self, beats: Vec<Beat>) {
        *self = Self::default();
        self.queue.extend(beats);
    }
    /// Waiting for the player's choice (the buttons are up).
    pub fn choosing(&self) -> bool {
        matches!(self.current, Some(Beat::Choose))
    }
    /// Nothing queued or playing.
    #[cfg(test)]
    pub fn idle(&self) -> bool {
        self.current.is_none() && self.queue.is_empty()
    }
    /// A line is on screen (for model warming: a calm moment, D-35).
    pub fn showing_line(&self) -> bool {
        matches!(self.current, Some(Beat::Line(_)))
    }
    /// Advance by `dt` game seconds. `confirm` was just pressed; `held` is held. A choice ends `Choose`
    /// from outside (`chosen`).
    pub fn step(&mut self, dt: f32, confirm: bool, held: bool) -> Option<Cue> {
        let mut cue = None;
        if self.current.is_none() {
            self.current = self.queue.pop_front();
            self.t = 0.;
            if let Some(Beat::Line(l)) = &self.current {
                self.shown.push(l.clone());
            }
        }
        let Some(beat) = self.current.clone() else {
            self.black = 0.;
            self.white = 0.;
            return None;
        };
        // Holding confirm also hurries the flashes and fades (design A5 test 4: under 0.7 s held).
        let hurried = held && matches!(beat, Beat::Flash | Beat::Fade(..));
        self.t += if hurried { dt * 2. } else { dt };
        let done = match &beat {
            Beat::Flash => {
                // Up at once, then down over the flash; a short dark gap before the next.
                self.white = (1. - self.t / FLASH_SECS).max(0.);
                self.t >= FLASH_SECS * 1.5
            }
            Beat::Fade(out, secs) => {
                let k = (self.t / secs).min(1.);
                self.black = if *out { k } else { 1. - k };
                self.t >= *secs
            }
            Beat::Line(_) => confirm || (held && self.t >= HELD_LINE_SECS) || self.t >= LINE_SECS,
            Beat::Choose => false,
            Beat::Return => {
                if !self.fading_in {
                    self.black = (self.t / RETURN_FADE_SECS).min(1.);
                    if self.t >= RETURN_FADE_SECS {
                        // Black: the battle ends behind it, then the field fades in.
                        cue = Some(Cue::LeaveBattle);
                        self.fading_in = true;
                        self.t = 0.;
                    }
                    false
                } else {
                    self.black = 1. - (self.t / RETURN_FADE_SECS).min(1.);
                    self.t >= RETURN_FADE_SECS
                }
            }
        };
        if done {
            if matches!(beat, Beat::Return) {
                self.fading_in = false;
                self.black = 0.;
            }
            if matches!(beat, Beat::Flash) {
                self.white = 0.;
            }
            self.current = None;
        }
        cue
    }
    /// The player chose: leave `Choose` and play what it caused.
    pub fn chosen(&mut self, beats: Vec<Beat>) {
        if self.choosing() {
            self.current = None;
        }
        self.queue.extend(beats);
    }
}

/// The game's director: the player plus what it last saw of the battle.
#[derive(Resource, Default)]
pub(super) struct Director {
    pub player: Player,
    /// The battle being directed (a world battle) and how much of its log has been played.
    directing: bool,
    log_seen: usize,
}

impl Director {
    /// A world battle's buttons are up (actions are taken only then).
    pub fn choosing(&self) -> bool {
        self.directing && self.player.choosing()
    }
    /// Directing a world battle (start, turns, ending).
    pub fn directing(&self) -> bool {
        self.directing
    }
    /// The field is fading in after a battle: movement waits.
    pub fn returning(&self) -> bool {
        self.player.fading_in
    }
}

#[derive(Component)]
pub(super) struct Black;
#[derive(Component)]
pub(super) struct White;

pub(super) fn setup(mut c: Commands) {
    for (white, z) in [(false, 250), (true, 251)] {
        let mut e = c.spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            BackgroundColor(Color::NONE),
            GlobalZIndex(z),
            // Never takes a click meant for the battle buttons under it.
            bevy::ui::FocusPolicy::Pass,
        ));
        if white {
            e.insert(White);
        } else {
            e.insert(Black);
        }
    }
}

/// Runs after the battle screen's controls: starts directing a world battle, plays the beats, queues a
/// choice's lines, and returns to the field.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut d: ResMut<Director>,
    mut screen: ResMut<battle_screen::Screen>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    p: Res<Preferences>,
    time: Res<Time>,
    mut black: Query<&mut BackgroundColor, (With<Black>, Without<White>)>,
    mut white: Query<&mut BackgroundColor, (With<White>, Without<Black>)>,
) {
    let d = &mut *d;
    let world = screen.active && screen.integrated;
    if world && !d.directing {
        d.directing = true;
        d.log_seen = screen.battle.log.len();
        let foe = screen.battle.mons[1].name.clone();
        let own = screen.battle.mons[0].name.clone();
        d.player.begin(start_beats(&foe, &own));
    } else if !screen.active && d.directing && !d.player.fading_in {
        // The battle ended some other way (a whiteout test, a reset): stop directing.
        d.directing = false;
        d.player = Player::default();
    }
    if d.directing || d.player.fading_in {
        // A choice made this frame: its lines, then the buttons again or the ending.
        if screen.active && d.player.choosing() && screen.battle.log.len() > d.log_seen {
            let new: Vec<String> = screen.battle.log[d.log_seen..].to_vec();
            d.log_seen = screen.battle.log.len();
            let over = screen.battle.winner.is_some();
            d.player.chosen(turn_beats(&new, over));
        }
        let dt = time.delta_secs().min(0.1) * f32::from(p.game_speed.max(1));
        let confirm = !p.menu && (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter));
        let held = !p.menu && (keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::Enter));
        if !p.menu {
            if let Some(Cue::LeaveBattle) = d.player.step(dt, confirm, held) {
                screen.active = false;
                d.directing = false;
                // Keys held through the battle do not carry over as a step on the field.
                keys.reset_all();
            }
        }
    }
    for mut bg in &mut black {
        bg.0 = Color::srgba(0., 0., 0., d.player.black);
    }
    for mut bg in &mut white {
        bg.0 = Color::srgba(1., 1., 1., d.player.white * 0.85);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays beats until `Choose` or the end, pressing nothing; returns the lines shown in order.
    fn play_until_choose(p: &mut Player) -> (Vec<String>, Option<Cue>) {
        let mut cue = None;
        for _ in 0..10_000 {
            if let Some(c) = p.step(1. / 60., false, false) {
                cue = Some(c);
            }
            if p.choosing() || p.idle() {
                break;
            }
        }
        (p.shown.clone(), cue)
    }

    #[test]
    fn the_start_plays_flashes_fade_and_lines_then_waits_for_a_choice() {
        let mut p = Player::default();
        p.begin(start_beats("Pidgey", "Charmander"));
        let mut saw_white = false;
        let mut saw_black = false;
        let mut secs = 0.;
        while !p.choosing() {
            p.step(1. / 60., false, false);
            saw_white |= p.white > 0.5;
            saw_black |= p.black > 0.99;
            secs += 1. / 60.;
            assert!(secs < 5., "the start never reached the buttons");
        }
        assert!(saw_white && saw_black);
        assert_eq!(p.shown, vec!["A wild PIDGEY appeared!".to_string(), "Go! CHARMANDER!".to_string()]);
        // Design A5 test 4: about 2.5 s untouched (under 2.6 s).
        assert!(secs < 2.6, "start took {secs:.2} s");
        assert_eq!(p.black, 0.);
    }

    #[test]
    fn confirm_skips_exactly_one_line_and_holding_runs_through() {
        let mut p = Player::default();
        p.begin(turn_beats(&["A".into(), "B".into(), "C".into()], false));
        p.step(0.01, false, false);
        assert_eq!(p.shown, vec!["A"]);
        p.step(0.01, true, true); // confirm: A is done
        p.step(0.01, false, false); // B starts
        assert_eq!(p.shown, vec!["A", "B"]);
        assert!(!p.choosing());
        // Holding confirm: each line still shows briefly, then the buttons.
        let mut frames = 0;
        while !p.choosing() {
            p.step(1. / 60., false, true);
            frames += 1;
            assert!(frames < 120);
        }
        assert_eq!(p.shown, vec!["A", "B", "C"]);
        // The start with confirm held: under 0.7 s once the screen is dark (A5 test 4).
        let mut s = Player::default();
        s.begin(start_beats("Rattata", "Bulbasaur"));
        let mut secs = 0.;
        while !s.choosing() {
            s.step(1. / 60., true, true);
            secs += 1. / 60.;
        }
        assert!(secs < 0.7, "held start took {secs:.2} s");
    }

    #[test]
    fn nothing_is_chosen_before_the_buttons_and_endings_return_by_themselves() {
        let mut p = Player::default();
        p.begin(start_beats("Pidgey", "Charmander"));
        for _ in 0..10 {
            p.step(1. / 60., false, false);
            assert!(!p.choosing());
        }
        play_until_choose(&mut p);
        assert!(p.choosing());
        // Win: the rules' lines, then the return, with a LeaveBattle cue while black, then the fade-in.
        p.chosen(turn_beats(&["CHARMANDER used SCRATCH!".into(), "Pidgey fainted. You won!".into(), "CHARMANDER gained 9 experience points!".into()], true));
        let (shown, cue) = play_until_choose(&mut p);
        assert_eq!(cue, Some(Cue::LeaveBattle));
        assert!(shown.ends_with(&["CHARMANDER used SCRATCH!".to_string(), "Pidgey fainted. You won!".to_string(), "CHARMANDER gained 9 experience points!".to_string()]));
        assert!(p.idle() && !p.fading_in && p.black == 0.);
        // Run: "Got away safely!" then the return. Fail to run: the line, the foe's turn, the buttons.
        let mut r = Player::default();
        r.begin(vec![Beat::Choose]);
        r.step(0.01, false, false);
        r.chosen(turn_beats(&["Can't escape!".into(), "PIDGEY used TACKLE!".into()], false));
        let (_, cue) = play_until_choose(&mut r);
        assert!(cue.is_none() && r.choosing());
        r.chosen(turn_beats(&["Got away safely!".into()], true));
        let (shown, cue) = play_until_choose(&mut r);
        assert_eq!(cue, Some(Cue::LeaveBattle));
        assert_eq!(shown.last().map(String::as_str), Some("Got away safely!"));
    }

    #[test]
    fn game_speed_speeds_the_beats_up() {
        let time_to_choose = |speed: f32| {
            let mut p = Player::default();
            p.begin(start_beats("Pidgey", "Charmander"));
            let mut secs = 0.;
            while !p.choosing() {
                p.step(speed / 60., false, false);
                secs += 1. / 60.;
            }
            secs
        };
        let one = time_to_choose(1.);
        let four = time_to_choose(4.);
        assert!(four < one / 3., "1x {one:.2} s, 4x {four:.2} s");
    }
}
