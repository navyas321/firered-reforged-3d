//! The battle director (BL-2927 step W2; design BATTLE-start-end-and-whiteout.md part A). It sits between
//! the battle rules, which still resolve a turn at once, and the screen: it turns what happened into a
//! queue of timed beats (a flash, a fade, a line of text, the buttons, the return) and plays them.
//!
//! - Start (A2): two white flashes and a fade to black, the stage fades in, "Wild PIDGEY appeared!",
//!   "Go! CHARMANDER!", then the buttons. Nothing can be chosen before the buttons.
//! - Each choice: the rules' new lines one by one, then the buttons again, or the ending (A3): the last
//!   lines, then the battle returns to the field by itself (fade out, back, fade in). Esc no longer
//!   leaves a world battle; the practice battle on B keeps its own Esc and is not directed.
//! - The catch (W3, A3): the ball flies in an arc and the Pokemon shrinks into it, the ball drops and
//!   rocks once per shake the formula gave (0 to 3), then bursts open with FireRed's line for that count
//!   and the battle goes on, or clicks shut: "Gotcha! PIDGEY was caught!", "PIDGEY was added to your
//!   team." (or "... was sent to the PC."), and the battle returns.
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
    /// A line of battle text, shown until confirm or for `line_secs` of its length.
    Line(String),
    /// The buttons: the queue waits here for the player's choice.
    Choose,
    /// The battle is over: fade out, back to the field, fade in.
    Return,
    /// The ball flies in an arc to the Pokemon, which shrinks into it (W3).
    Throw,
    /// The ball lies on the ground and rocks once.
    Rock,
    /// The ball bursts open and the Pokemon comes back out.
    BreakOut,
    /// The ball clicks shut: caught.
    Click,
}

/// Where the ball is, for the stage to draw (W3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ball {
    /// In flight, 0 at the thrower to 1 at the Pokemon.
    Flying(f32),
    /// On the ground, tilted by this many radians.
    Resting(f32),
    /// Bursting open, 0 to 1.
    Opening(f32),
}

const THROW_SECS: f32 = 0.7;
const ROCK_SECS: f32 = 0.55;
const BREAK_SECS: f32 = 0.3;
const CLICK_SECS: f32 = 0.4;

/// The shakes FireRed's catch line stands for (0 to 3), or 4 for "Gotcha!" (battle.rs `catch`).
pub(super) fn catch_shakes(line: &str) -> Option<u8> {
    match line {
        "Oh no! The Pokémon broke free!" => Some(0),
        "Aww! It appeared to be caught!" => Some(1),
        "Aargh! Almost had it!" => Some(2),
        "Shoot! It was so close too!" => Some(3),
        l if l.starts_with("Gotcha! ") => Some(4),
        _ => None,
    }
}

/// A catch's beats (W3): the throw, one rock per shake (three before a click), then the break-out and
/// FireRed's line, or the click, "Gotcha!" and where the Pokemon went.
pub(super) fn catch_beats(line: &str, shakes: u8, foe: &str, to_team: bool) -> Vec<Beat> {
    let mut beats = vec![Beat::Throw];
    beats.extend(std::iter::repeat_n(Beat::Rock, usize::from(shakes.min(3))));
    if shakes >= 4 {
        let name = foe.to_uppercase();
        beats.push(Beat::Click);
        beats.push(Beat::Line(line.to_owned()));
        beats.push(Beat::Line(if to_team { format!("{name} was added to your team.") } else { format!("{name} was sent to the PC.") }));
    } else {
        beats.push(Beat::BreakOut);
        beats.push(Beat::Line(line.to_owned()));
    }
    beats
}

/// How long a flash, a line and each half of the return take (seconds at 1x).
const FLASH_SECS: f32 = 0.1;
/// A line stays long enough to be read (owner, 2026-11-29: "Battles are still a bit too fast maybe add a
/// delay between each action"): a base time plus a little per letter, up to a limit. Confirm still moves
/// on at once. It was 0.85 s for every line.
/// The opening's two lines keep the old time, so the start stays about 2.5 s (design A5).
const OPENING_LINE_SECS: f32 = 0.85;
const LINE_BASE_SECS: f32 = 1.0;
const LINE_SECS_PER_LETTER: f32 = 0.03;
const LINE_MAX_SECS: f32 = 2.4;
pub(super) fn line_secs(line: &str) -> f32 {
    (LINE_BASE_SECS + LINE_SECS_PER_LETTER * line.chars().count() as f32).min(LINE_MAX_SECS)
}
const RETURN_FADE_SECS: f32 = 0.3;
/// Holding confirm runs through the lines, each shown at least this long.
const HELD_LINE_SECS: f32 = 0.12;
/// The longest a line waits for the stage's animation (the longest attack clips are about 2.4 s).
const HOLD_MAX_SECS: f32 = 3.2;

/// OAK at the first battle's start, after "Go! {mon}!" (battle_controller_oak_old_man.c 452, PrintOakText_ForPetesSake
/// 626-700: gText_ForPetesSake, gText_TheTrainerThat, gText_TryBattling, battle_message.c 507-509). One entry a page,
/// "\l" read as a line break, "{B_PLAYER_NAME}" filled in where it is used.
pub(super) const OAK_FIRST_BATTLE_START: [&str; 7] = [
    "OAK: Oh, for Pete's sake…\nSo pushy, as always.",
    "{B_PLAYER_NAME}.",
    "You've never had a POKéMON battle\nbefore, have you?",
    "A POKéMON battle is when TRAINERS\npit their POKéMON against each\nother.",
    "The TRAINER that makes the other\nTRAINER's POKéMON faint by lowering\ntheir HP to “0,” wins.",
    "But rather than talking about it,\nyou'll learn more from experience.",
    "Try battling and see for yourself.",
];

/// A battle's opening lines in FireRed's words, before "Go! {mon}!": a trainer's sText_Trainer1WantsToBattle and
/// sText_Trainer1SentOutPkmn ("{class} {name}\nwould like to battle!", "{class} {name} sent\nout {mon}!",
/// battle_message.c 388, 391), a wild one's sText_WildPkmnAppeared ("Wild {mon} appeared!", 380). `trainer` is the
/// trainer's class and name ("BUG CATCHER RICK").
pub(super) fn opening_lines(trainer: Option<&str>, foe: &str) -> Vec<String> {
    let foe = foe.to_uppercase();
    match trainer {
        Some(t) => vec![format!("{t}\nwould like to battle!"), format!("{t} sent\nout {foe}!")],
        None => vec![format!("Wild {foe} appeared!")],
    }
}

/// The opening (design A2): two flashes and a fade to black, the stage fades in, the opening lines (`opening`, FireRed's:
/// opening_lines), "Go! {mon}!" (sText_GoPkmn, battle_message.c 399), then `after` (OAK in the first battle), then the
/// buttons.
pub(super) fn start_beats_from(opening: &[String], own: &str, after: &[String]) -> Vec<Beat> {
    let mut beats = vec![Beat::Flash, Beat::Flash, Beat::Fade(true, 0.2), Beat::Fade(false, 0.3)];
    beats.extend(opening.iter().map(|l| Beat::Line(l.clone())));
    beats.push(Beat::Line(format!("Go! {}!", own.to_uppercase())));
    beats.extend(after.iter().map(|l| Beat::Line(l.clone())));
    beats.push(Beat::Choose);
    beats
}

/// A wild battle's opening (start_beats_from with its one line), for the tests.
#[cfg(test)]
pub(super) fn start_beats(foe: &str, own: &str) -> Vec<Beat> {
    start_beats_from(&opening_lines(None, foe), own, &[])
}

/// After a choice: the rules' new lines, then the buttons again, or (the battle over) the return. A
/// catch line becomes the catch (W3); `foe` and `to_team` say what a catch line names.
#[cfg(test)]
pub(super) fn turn_beats(new_lines: &[String], over: bool) -> Vec<Beat> {
    turn_beats_with(new_lines, over, "", true)
}

pub(super) fn turn_beats_with(new_lines: &[String], over: bool, foe: &str, to_team: bool) -> Vec<Beat> {
    let mut beats = Vec::new();
    for l in new_lines.iter().filter(|l| !l.trim().is_empty()) {
        match catch_shakes(l) {
            Some(shakes) => beats.extend(catch_beats(l, shakes, foe, to_team)),
            None => beats.push(Beat::Line(l.clone())),
        }
    }
    beats.push(if over { Beat::Return } else { Beat::Choose });
    beats
}

/// The lines a choice added (BL-2944). The rules clear their log at the start of every move turn
/// (`log_starts` goes up) and append to it otherwise (a catch, a run, the foe's turn after them, a
/// send-in): after a clear the whole log is new, else what follows the lines already seen.
pub(super) fn new_lines(log: &[String], starts: u32, seen_len: usize, seen_starts: u32) -> Option<Vec<String>> {
    if starts != seen_starts {
        return Some(log.to_vec());
    }
    (log.len() > seen_len).then(|| log[seen_len..].to_vec())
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
    /// The player has chosen at least once: the opening is over and lines take `line_secs`.
    turns_begun: bool,
    /// Counts the lines shown; a change means a new line has just come up (the stage animates by it).
    pub serial: u32,
    /// The stage is still playing the animation this line stands for: the line stays (BL-3059). Confirm
    /// still moves on, and a line never waits longer than `HOLD_MAX_SECS`.
    pub hold: bool,
    /// The ball, while a catch plays (W3), and how far the Pokemon is inside it (0 out, 1 in).
    pub ball: Option<Ball>,
    pub foe_hidden: f32,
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
    /// Nothing queued, playing or fading in (a battle can start).
    pub fn idle_or_done(&self) -> bool {
        self.current.is_none() && self.queue.is_empty() && !self.fading_in
    }
    /// The ball is still in the air, on the ground or about to be: a catch has not been seen to succeed
    /// or fail yet, although the battle already knows (the music waits for this, BL-3049).
    pub fn ball_in_play(&self) -> bool {
        let ball = |b: &Beat| matches!(b, Beat::Throw | Beat::Rock | Beat::BreakOut | Beat::Click);
        self.current.as_ref().is_some_and(ball) || self.queue.iter().any(ball)
    }
    /// The line on screen now.
    pub fn line(&self) -> Option<&str> {
        match &self.current {
            Some(Beat::Line(l)) => Some(l),
            _ => None,
        }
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
            self.hold = false;
            if let Some(Beat::Line(l)) = &self.current {
                self.shown.push(l.clone());
                self.serial = self.serial.wrapping_add(1);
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
            Beat::Line(line) => {
                let stay = if self.turns_begun { line_secs(line) } else { OPENING_LINE_SECS };
                let waiting = self.hold && self.t < HOLD_MAX_SECS;
                confirm || (held && self.t >= HELD_LINE_SECS) || (self.t >= stay && !waiting)
            }
            Beat::Choose => false,
            Beat::Throw => {
                let k = (self.t / THROW_SECS).min(1.);
                self.ball = Some(Ball::Flying(k));
                // The Pokemon shrinks into the ball over the last third of the flight.
                self.foe_hidden = ((k - 0.66) / 0.34).clamp(0., 1.);
                self.t >= THROW_SECS
            }
            Beat::Rock => {
                let k = (self.t / ROCK_SECS).min(1.);
                // One rock: tip one way and back, then a short rest.
                let tilt = if k < 0.7 { (k / 0.7 * std::f32::consts::TAU).sin() * 0.4 } else { 0. };
                self.ball = Some(Ball::Resting(tilt));
                self.foe_hidden = 1.;
                self.t >= ROCK_SECS
            }
            Beat::BreakOut => {
                let k = (self.t / BREAK_SECS).min(1.);
                self.ball = Some(Ball::Opening(k));
                self.foe_hidden = 1. - k;
                if self.t >= BREAK_SECS {
                    self.ball = None;
                    self.foe_hidden = 0.;
                    true
                } else {
                    false
                }
            }
            Beat::Click => {
                self.ball = Some(Ball::Resting(0.));
                self.foe_hidden = 1.;
                self.t >= CLICK_SECS
            }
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
        self.turns_begun = true;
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
    starts_seen: u32,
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
    session: Res<super::persistence::Session>,
    time: Res<Time>,
    mut black: Query<&mut BackgroundColor, (With<Black>, Without<White>)>,
    mut white: Query<&mut BackgroundColor, (With<White>, Without<Black>)>,
) {
    let d = &mut *d;
    let world = screen.active && screen.integrated;
    if world && !d.directing {
        d.directing = true;
        d.log_seen = screen.battle.log.len();
        d.starts_seen = screen.battle.log_starts;
        let foe = screen.battle.mons[1].name.clone();
        let own = screen.battle.mons[0].name.clone();
        let opening = if screen.opening.is_empty() { opening_lines(None, &foe) } else { screen.opening.clone() };
        let player = session.state.player_name();
        let after: Vec<String> = if screen.battle.first_battle {
            OAK_FIRST_BATTLE_START.iter().map(|l| l.replace("{B_PLAYER_NAME}", player)).collect()
        } else {
            Vec::new()
        };
        d.player.begin(start_beats_from(&opening, &own, &after));
    } else if !screen.active && d.directing && !d.player.fading_in {
        // The battle ended some other way (a whiteout test, a reset): stop directing.
        d.directing = false;
        d.player = Player::default();
    }
    if d.directing || d.player.fading_in {
        // A choice made this frame: its lines, then the buttons again or the ending.
        let added = if screen.active && d.player.choosing() {
            new_lines(&screen.battle.log, screen.battle.log_starts, d.log_seen, d.starts_seen)
        } else {
            None
        };
        if let Some(new) = added {
            d.log_seen = screen.battle.log.len();
            d.starts_seen = screen.battle.log_starts;
            // A move waiting to be learned keeps the battle open for its question (BL-2967).
            let over = screen.battle.winner.is_some() && screen.learn.is_empty();
            // A caught Pokemon joins the team if there is room (the field adds it after the battle).
            let to_team = session.state.party.len() < 6;
            let foe = screen.battle.mons[1].name.clone();
            d.player.chosen(turn_beats_with(&new, over, &foe, to_team));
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

    /// FireRed's openings: a trainer's two lines (sText_Trainer1WantsToBattle, sText_Trainer1SentOutPkmn), then
    /// "Go! {mon}!", then (the first battle) OAK's pages, then the buttons; a wild one says "Wild {mon} appeared!".
    #[test]
    fn the_opening_is_firered_s() {
        let opening = opening_lines(Some("RIVAL BLUE"), "Squirtle");
        assert_eq!(opening, vec!["RIVAL BLUE\nwould like to battle!".to_string(), "RIVAL BLUE sent\nout SQUIRTLE!".to_string()]);
        let after: Vec<String> = OAK_FIRST_BATTLE_START.iter().map(|l| l.replace("{B_PLAYER_NAME}", "RED")).collect();
        let mut p = Player::default();
        p.begin(start_beats_from(&opening, "Charmander", &after));
        let (shown, _) = play_until_choose(&mut p);
        assert_eq!(&shown[..3], &[opening[0].clone(), opening[1].clone(), "Go! CHARMANDER!".to_string()]);
        assert_eq!(shown[3], "OAK: Oh, for Pete's sake…\nSo pushy, as always.");
        assert_eq!(shown[4], "RED.");
        assert_eq!(shown.len(), 3 + OAK_FIRST_BATTLE_START.len());
        assert_eq!(opening_lines(None, "pidgey"), vec!["Wild PIDGEY appeared!".to_string()]);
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
        assert_eq!(p.shown, vec!["Wild PIDGEY appeared!".to_string(), "Go! CHARMANDER!".to_string()]);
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

    /// A line stays long enough to read, longer for a longer line, never past the limit; confirm still
    /// moves on at once (owner, 2026-11-29).
    #[test]
    fn a_line_stays_by_its_length_and_confirm_moves_on() {
        assert!((line_secs("Go! SKY!") - 1.24).abs() < 0.001);
        assert!(line_secs("Bulbasaur used TACKLE!") > 1.6 && line_secs("Bulbasaur used TACKLE!") < 1.7);
        assert_eq!(line_secs(&"x".repeat(200)), LINE_MAX_SECS);
        let turn = || {
            let mut p = Player::default();
            p.begin(vec![Beat::Choose]);
            p.step(0.01, false, false);
            p.chosen(vec![Beat::Line("Bulbasaur used TACKLE!".into()), Beat::Choose]);
            p.step(0.01, false, false);
            p
        };
        let mut p = turn();
        p.step(0.9, false, false);
        assert!(p.showing_line(), "a turn's line is still on screen after 0.9 s (it left at 0.85 s before)");
        p.step(0.9, false, false);
        p.step(0.01, false, false);
        assert!(p.choosing(), "gone by itself after its time");
        let mut p = turn();
        p.step(0.01, true, false);
        p.step(0.01, false, false);
        assert!(p.choosing(), "confirm moves on at once");
    }

    /// A line waits while the stage holds it, moves on at confirm, and never waits past the limit.
    #[test]
    fn a_held_line_waits_for_the_stage_but_not_for_ever() {
        let turn = || {
            let mut p = Player::default();
            p.begin(vec![Beat::Choose]);
            p.step(0.01, false, false);
            p.chosen(vec![Beat::Line("Go!".into()), Beat::Choose]);
            p.step(0.01, false, false);
            p
        };
        let mut p = turn();
        let first = p.serial;
        assert_eq!(p.line(), Some("Go!"));
        p.hold = true;
        p.step(2.0, false, false);
        assert!(p.showing_line(), "past its own time, still held");
        p.hold = false;
        p.step(0.01, false, false);
        p.step(0.01, false, false);
        assert!(p.choosing(), "released: it goes");
        let mut p = turn();
        assert_eq!(p.serial, first, "one line, one count");
        p.hold = true;
        p.step(0.01, true, false);
        p.step(0.01, false, false);
        assert!(p.choosing(), "confirm moves on although held");
        let mut p = turn();
        p.hold = true;
        p.step(HOLD_MAX_SECS + 0.1, false, false);
        p.hold = true;
        p.step(0.01, false, false);
        assert!(p.choosing(), "never past the limit");
    }

    /// The ball counts as in play from the throw to the click or the break-out, and not after.
    #[test]
    fn the_ball_is_in_play_until_it_clicks_or_breaks() {
        let mut p = Player::default();
        p.begin(vec![Beat::Throw, Beat::Rock, Beat::Click, Beat::Line("Gotcha! Pidgey was caught!".into()), Beat::Choose]);
        assert!(p.ball_in_play(), "queued");
        let mut steps = 0;
        while p.ball_in_play() && steps < 2000 {
            p.step(0.01, false, false);
            steps += 1;
        }
        p.step(0.01, false, false);
        assert!(p.showing_line() && !p.ball_in_play(), "the line after the click is on screen and the ball is done ({steps} steps)");
    }

    #[test]
    fn a_catch_throws_rocks_once_per_shake_then_breaks_out_or_clicks() {
        // Two shakes: throw, two rocks, the break-out and its line, the foe's turn, the buttons.
        let beats = turn_beats_with(&["Aargh! Almost had it!".into(), "PIDGEY used TACKLE!".into()], false, "Pidgey", true);
        assert_eq!(beats, vec![Beat::Throw, Beat::Rock, Beat::Rock, Beat::BreakOut, Beat::Line("Aargh! Almost had it!".into()), Beat::Line("PIDGEY used TACKLE!".into()), Beat::Choose]);
        // Caught: three rocks, the click, "Gotcha!", where it went, the return.
        let beats = turn_beats_with(&["Gotcha! Pidgey was caught!".into()], true, "Pidgey", false);
        assert_eq!(beats, vec![Beat::Throw, Beat::Rock, Beat::Rock, Beat::Rock, Beat::Click, Beat::Line("Gotcha! Pidgey was caught!".into()), Beat::Line("PIDGEY was sent to the PC.".into()), Beat::Return]);
        // No shake: straight out again.
        assert_eq!(catch_beats("Oh no! The Pokémon broke free!", 0, "Rattata", true)[..2], [Beat::Throw, Beat::BreakOut]);
        // Played: the Pokemon is inside while the ball rocks, and back out after the break-out.
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        p.chosen(turn_beats_with(&["Aww! It appeared to be caught!".into()], false, "Pidgey", true));
        let mut inside_while_rocking = false;
        for _ in 0..600 {
            p.step(1. / 60., false, false);
            if matches!(p.ball, Some(Ball::Resting(_))) {
                inside_while_rocking |= p.foe_hidden == 1.;
            }
            if p.choosing() {
                break;
            }
        }
        assert!(inside_while_rocking && p.choosing() && p.ball.is_none() && p.foe_hidden == 0.);
    }

    #[test]
    fn a_new_turns_log_is_played_whole_and_additions_only_once() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // Lines added to the same log (a catch, then the foe's turn): only the new ones.
        assert_eq!(new_lines(&l(&["a", "b", "c"]), 1, 2, 1), Some(l(&["c"])));
        assert_eq!(new_lines(&l(&["a", "b"]), 1, 2, 1), None);
        // A move turn cleared it: the whole log, shorter or longer than before.
        assert_eq!(new_lines(&l(&["d"]), 2, 3, 1), Some(l(&["d"])));
        assert_eq!(new_lines(&l(&["d", "e", "f", "g"]), 2, 3, 1), Some(l(&["d", "e", "f", "g"])));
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
