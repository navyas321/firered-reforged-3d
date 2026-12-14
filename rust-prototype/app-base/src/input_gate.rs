//! Which device the player is using, and what to do with keyboard and mouse input that arrives while
//! they use the controller (BL-2952, decision D-47).
//!
//! Software that mirrors a controller as keyboard and mouse (a launcher's desktop layout, a streaming
//! host, a remapper) sends its keys and mouse moves while the controller is in use, sometimes a little
//! before the game reads the controller. The game cannot tell such a copy from a real key, so it judges by
//! time instead of by the kind of event, and knows nothing about any particular mirror:
//! 1. The controller is in use while any button is down, a trigger is past TOUCH, or a stick is past
//!    TOUCH (raw, far below the walking threshold), and for IN_USE_SECS after. A stick resting between
//!    TOUCH and its own acting level (the left stick walks from 0.35, the right stick turns the camera
//!    from 0.18) without moving for DRIFT_SECS stops counting, so a worn stick never locks the keyboard
//!    out; a stick the game is acting on always counts.
//! 2. While the controller is in use, a key press, mouse click or mouse movement does nothing (no
//!    action, no camera, no prompt switch), and a dropped key stays ignored until it is released. Keys
//!    held before the controller was touched keep working.
//! 3. Prompts on the controller and the controller still: a key press, a mouse click, or mouse movement
//!    of MOUSE_DISTANCE pixels within HOLD_BACK_SECS is held back for HOLD_BACK_SECS. If the controller comes into use within that time it was a copy and is dropped;
//!    otherwise it acts (once, even if it was already released) and the prompts switch to keyboard.
//! 4. Prompts on keyboard: keys act at once; any controller use switches the prompts to the controller.
//!    A controller connected at launch starts the game on controller prompts.
//! 5. Every prompt switch, dropped key and held-back key leaves one line for the input trail file, with
//!    the gap to the nearest controller input (ordinary typing leaves nothing).
//! Losing the window's focus forgets dropped and held-back keys: their releases happen elsewhere.
//! Known limit: the very first controller press after real keyboard use can act twice if a copy of it
//! beats the game's reading of the controller (rule 4 lets keys act at once on keyboard prompts).
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::MouseButton;
use bevy::math::Vec2;
use std::collections::HashSet;

/// Raw stick deflection and trigger pull that count as the controller being in use.
pub const TOUCH: f32 = 0.1;
/// Seconds after the controller was last in use that keyboard and mouse input is still taken as its copy.
pub const IN_USE_SECS: f32 = 0.25;
/// A stick resting between TOUCH and its acting level, moving less than DRIFT_STEP, stops counting after this.
pub const DRIFT_SECS: f32 = 2.0;
pub const DRIFT_STEP: f32 = 0.03;
/// With controller prompts and the controller still, a key or mouse input waits this long.
pub const HOLD_BACK_SECS: f32 = 0.05;
/// Mouse movement (pixels, window focused) within HOLD_BACK_SECS that counts as moving the mouse: judged
/// over time, not per frame, so it is the same at 30 and 240 frames a second.
pub const MOUSE_DISTANCE: f32 = 30.;
/// Seconds after start within which a connected controller starts the game on controller prompts.
pub const LAUNCH_SECS: f32 = 1.0;

/// The controller as read this frame, across every connected pad.
#[derive(Clone, Debug, Default)]
pub struct PadReading {
    /// Any button down (triggers excluded).
    pub buttons: bool,
    /// The strongest trigger pull, 0 to 1.
    pub trigger: f32,
    /// Every stick of every pad, in a stable order, with the deflection the game acts on it from.
    pub sticks: Vec<(Vec2, f32)>,
}

/// Keyboard and mouse input this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    KeyDown { key: KeyCode, repeat: bool },
    KeyUp(KeyCode),
    ButtonDown(MouseButton),
    ButtonUp(MouseButton),
    /// Mouse movement this frame, in pixels.
    Motion(f32),
}

/// A held-back input that is now to act.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Press the key; `still_down` false: it was released meanwhile, so press it for one frame.
    Key { key: KeyCode, still_down: bool },
    Button { button: MouseButton, still_down: bool },
}

/// What the frame's input handling must do.
#[derive(Debug, Default)]
pub struct Out {
    /// Keys to take back out of the game's key state (dropped or held back).
    pub drop_keys: Vec<KeyCode>,
    pub drop_buttons: Vec<MouseButton>,
    /// The mouse movement this frame does nothing.
    pub hold_motion: bool,
    /// Held-back inputs that act now.
    pub act: Vec<Act>,
    /// Keys and buttons that acted at once this frame (for screens that read typed keys).
    pub passed: Vec<KeyCode>,
    /// Lines for the input trail file.
    pub trail: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Key(KeyCode),
    Button(MouseButton),
    Motion,
}

#[derive(Debug, Default)]
pub struct Gate {
    /// The prompts name controller buttons.
    pub pad_prompts: bool,
    /// When the controller was last in use (rule 1, without the tail).
    last_use: Option<f32>,
    /// Per stick: where it rested and since when (drift guard).
    rest: Vec<(Vec2, f32)>,
    ignored_keys: HashSet<KeyCode>,
    ignored_buttons: HashSet<MouseButton>,
    /// Held-back inputs: what, when, and whether it was released meanwhile.
    held: Vec<(Held, f32, bool)>,
    launched: bool,
    /// Recent mouse movement: when, and how far (pixels).
    motion: Vec<(f32, f32)>,
}

fn ms(secs: f32) -> i64 {
    (secs * 1000.).round() as i64
}

impl Gate {
    /// The controller counts as in use this frame (rule 1, without the IN_USE_SECS tail).
    fn touched(&mut self, now: f32, pad: &PadReading) -> bool {
        self.rest.resize(pad.sticks.len(), (Vec2::ZERO, now));
        let mut stick = false;
        for ((v, acting), rest) in pad.sticks.iter().zip(self.rest.iter_mut()) {
            let len = v.length();
            if len <= TOUCH || len >= *acting || v.distance(rest.0) > DRIFT_STEP {
                *rest = (*v, now);
            }
            if len > TOUCH && (len >= *acting || now - rest.1 < DRIFT_SECS) {
                stick = true;
            }
        }
        pad.buttons || pad.trigger > TOUCH || stick
    }

    /// The window lost focus: releases happen elsewhere, so nothing stays dropped or held back.
    pub fn focus_lost(&mut self) {
        self.ignored_keys.clear();
        self.ignored_buttons.clear();
        self.held.clear();
        self.motion.clear();
    }

    fn gap(&self, now: f32) -> String {
        match self.last_use {
            Some(t) => format!("last controller input {} ms before", ms(now - t)),
            None => "no controller input yet".into(),
        }
    }

    /// One frame. `connected`: a controller is connected.
    pub fn step(&mut self, now: f32, connected: bool, pad: &PadReading, events: &[Event]) -> Out {
        let mut out = Out::default();
        // Rule 4: a controller connected at launch starts on controller prompts.
        if !self.launched {
            if connected && !self.pad_prompts && now <= LAUNCH_SECS {
                self.pad_prompts = true;
                out.trail.push(format!("{now:.3}s prompts start on the controller (connected at launch)"));
            }
            if connected || now > LAUNCH_SECS {
                self.launched = true;
            }
        }
        let touched = connected && self.touched(now, pad);
        if touched {
            self.last_use = Some(now);
        }
        let in_use = touched || self.last_use.is_some_and(|t| now - t < IN_USE_SECS);
        // Rule 4: any controller use switches to controller prompts.
        if touched && !self.pad_prompts {
            self.pad_prompts = true;
            out.trail.push(format!("{now:.3}s prompts switch to the controller"));
        }
        if !connected && self.pad_prompts && self.launched {
            self.pad_prompts = false;
            out.trail.push(format!("{now:.3}s prompts switch to keyboard (controller disconnected)"));
        }
        // A release read this frame counts before the held-back inputs act: a key let go in the very frame its hold-back ends acts for one
        // frame (`still_down` false). Counted after, it acted as still down, and nothing ever lifted it again: its release had been read
        // already, so the key stayed pressed in the game, and a controller button that stands for the same key (B is Shift on most
        // screens) gave no new press, so B could not close the BOXES (BUG-166059b4).
        for ev in events {
            let up = match *ev {
                Event::KeyUp(k) => Held::Key(k),
                Event::ButtonUp(b) => Held::Button(b),
                _ => continue,
            };
            for h in self.held.iter_mut().filter(|h| h.0 == up) {
                h.2 = true;
            }
        }
        // Rule 3: held-back inputs drop when the controller comes into use, or act once their time is up.
        let mut keep = Vec::new();
        for (what, at, released) in std::mem::take(&mut self.held) {
            if touched {
                match what {
                    Held::Key(k) if !released => {
                        self.ignored_keys.insert(k);
                    }
                    Held::Button(b) if !released => {
                        self.ignored_buttons.insert(b);
                    }
                    _ => {}
                }
                out.trail.push(format!("{now:.3}s dropped {what:?} held back at {at:.3}s: the controller came into use {} ms after it", ms(now - at)));
            } else if now - at >= HOLD_BACK_SECS {
                match what {
                    Held::Key(key) => out.act.push(Act::Key { key, still_down: !released }),
                    Held::Button(button) => out.act.push(Act::Button { button, still_down: !released }),
                    Held::Motion => {}
                }
                if self.pad_prompts {
                    self.pad_prompts = false;
                    out.trail.push(format!("{now:.3}s prompts switch to keyboard: {what:?} held back {} ms; {}", ms(now - at), self.gap(at)));
                }
            } else {
                keep.push((what, at, released));
            }
        }
        self.held = keep;
        let held_key = |held: &[(Held, f32, bool)], k: KeyCode| held.iter().any(|(w, _, _)| *w == Held::Key(k));
        let held_button = |held: &[(Held, f32, bool)], b: MouseButton| held.iter().any(|(w, _, _)| *w == Held::Button(b));
        for ev in events {
            match *ev {
                Event::KeyUp(k) => {
                    self.ignored_keys.remove(&k);
                    for h in self.held.iter_mut().filter(|h| h.0 == Held::Key(k)) {
                        h.2 = true;
                    }
                }
                Event::ButtonUp(b) => {
                    self.ignored_buttons.remove(&b);
                    for h in self.held.iter_mut().filter(|h| h.0 == Held::Button(b)) {
                        h.2 = true;
                    }
                }
                Event::KeyDown { key, repeat } => {
                    if self.ignored_keys.contains(&key) || held_key(&self.held, key) {
                        out.drop_keys.push(key);
                    } else if repeat {
                        // A repeat of a key that already acts.
                    } else if in_use {
                        self.ignored_keys.insert(key);
                        out.drop_keys.push(key);
                        out.trail.push(format!("{now:.3}s dropped key {key:?}: controller in use, {}", self.gap(now)));
                    } else if self.pad_prompts {
                        self.held.push((Held::Key(key), now, false));
                        out.drop_keys.push(key);
                        out.trail.push(format!("{now:.3}s held back key {key:?}: controller prompts, {}", self.gap(now)));
                    } else {
                        out.passed.push(key);
                    }
                }
                Event::ButtonDown(b) => {
                    if self.ignored_buttons.contains(&b) || held_button(&self.held, b) {
                        out.drop_buttons.push(b);
                    } else if in_use {
                        self.ignored_buttons.insert(b);
                        out.drop_buttons.push(b);
                        out.trail.push(format!("{now:.3}s dropped mouse {b:?}: controller in use, {}", self.gap(now)));
                    } else if self.pad_prompts {
                        self.held.push((Held::Button(b), now, false));
                        out.drop_buttons.push(b);
                        out.trail.push(format!("{now:.3}s held back mouse {b:?}: controller prompts, {}", self.gap(now)));
                    }
                }
                Event::Motion(px) => {
                    self.motion.push((now, px));
                    self.motion.retain(|(t, _)| now - *t <= HOLD_BACK_SECS);
                    let moved: f32 = self.motion.iter().map(|(_, d)| d).sum();
                    if in_use {
                        out.hold_motion = true;
                    } else if self.pad_prompts && moved >= MOUSE_DISTANCE {
                        out.hold_motion = true;
                        if !self.held.iter().any(|(w, _, _)| *w == Held::Motion) {
                            self.held.push((Held::Motion, now, true));
                            out.trail.push(format!("{now:.3}s held back mouse movement ({moved:.0} px in {} ms): controller prompts, {}", ms(HOLD_BACK_SECS), self.gap(now)));
                        }
                    } else if self.held.iter().any(|(w, _, _)| *w == Held::Motion) {
                        out.hold_motion = true;
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run at a fixed frame rate: `pad(t)` is the controller, `events(t0, t1)` the keyboard and mouse
    /// input arriving in (t0, t1]. Returns each frame's time and output.
    fn run(gate: &mut Gate, fps: f32, from: f32, to: f32, pad: impl Fn(f32) -> PadReading, events: impl Fn(f32, f32) -> Vec<Event>) -> Vec<(f32, Out)> {
        let dt = 1. / fps;
        let mut t = from;
        let mut frames = Vec::new();
        while t < to {
            let next = t + dt;
            let out = gate.step(next, true, &pad(next), &events(t, next));
            frames.push((next, out));
            t = next;
        }
        frames
    }
    const LEFT: f32 = 0.35;
    const RIGHT: f32 = 0.18;
    fn stick(v: f32) -> PadReading {
        PadReading { sticks: vec![(Vec2::new(0., v), LEFT), (Vec2::ZERO, RIGHT)], ..Default::default() }
    }
    fn look(v: f32) -> PadReading {
        PadReading { sticks: vec![(Vec2::ZERO, LEFT), (Vec2::new(v, 0.), RIGHT)], ..Default::default() }
    }
    fn at(t: f32, e: Event) -> impl Fn(f32, f32) -> Vec<Event> {
        move |a, b| if a < t && t <= b { vec![e] } else { vec![] }
    }
    fn up(key: KeyCode) -> Event {
        Event::KeyDown { key, repeat: false }
    }
    /// A gate on controller prompts, the controller used last at time 0.
    fn on_controller() -> Gate {
        let mut g = Gate::default();
        g.step(0.0, true, &stick(1.0), &[]);
        g.step(0.01, true, &stick(0.0), &[]);
        assert!(g.pad_prompts);
        g
    }
    fn acted(frames: &[(f32, Out)]) -> Vec<(f32, Act)> {
        frames.iter().flat_map(|(t, o)| o.act.iter().map(move |a| (*t, *a))).collect()
    }
    fn passed(frames: &[(f32, Out)]) -> usize {
        frames.iter().map(|(_, o)| o.passed.len()).sum()
    }

    #[test]
    fn a_copy_arriving_before_the_controller_reading_is_dropped() {
        for fps in [30., 240.] {
            let mut g = on_controller();
            // Still for 2 s, then a copied arrow 20 ms before the stick reading.
            let frames = run(&mut g, fps, 0.01, 4.0, |t| stick(if t >= 2.02 { 1.0 } else { 0.0 }), at(2.0, up(KeyCode::ArrowUp)));
            assert!(acted(&frames).is_empty() && passed(&frames) == 0, "{fps} fps: the copy acted");
            let flips = frames.iter().flat_map(|(_, o)| &o.trail).filter(|l| l.contains("switch to keyboard")).count();
            assert_eq!(flips, 0, "{fps} fps: prompts flipped");
            assert!(g.pad_prompts);
            // Its repeats stay ignored until it is released.
            let out = g.step(4.01, true, &stick(1.0), &[Event::KeyDown { key: KeyCode::ArrowUp, repeat: true }]);
            assert_eq!(out.drop_keys, [KeyCode::ArrowUp]);
        }
    }

    #[test]
    fn copies_arriving_after_the_controller_reading_are_dropped() {
        for fps in [30., 240.] {
            for delay in [0.02, 0.05, 0.1] {
                let mut g = on_controller();
                let frames = run(&mut g, fps, 0.01, 3.0, |t| stick(if t >= 2.0 { 1.0 } else { 0.0 }), at(2.0 + delay, up(KeyCode::ArrowUp)));
                assert!(acted(&frames).is_empty() && passed(&frames) == 0, "{fps} fps, {delay} s: the copy acted");
                assert!(g.pad_prompts, "{fps} fps, {delay} s: prompts flipped");
                assert!(frames.iter().flat_map(|(_, o)| &o.drop_keys).any(|k| *k == KeyCode::ArrowUp));
            }
        }
    }

    #[test]
    fn a_stick_barely_pushed_counts_as_in_use() {
        for fps in [30., 240.] {
            // Prompts on keyboard; the stick at 0.2 (under our walking threshold) with a copied arrow.
            let mut g = Gate { launched: true, ..Gate::default() };
            let frames = run(&mut g, fps, 0.0, 1.0, |t| stick(if t >= 0.5 { 0.2 } else { 0.0 }), at(0.52, up(KeyCode::ArrowUp)));
            assert!(acted(&frames).is_empty() && passed(&frames) == 0, "{fps} fps: the copy acted");
            assert!(g.pad_prompts, "{fps} fps: the stick did not switch the prompts to the controller");
        }
    }

    #[test]
    fn a_real_key_after_the_controller_is_still_acts_once_and_switches() {
        for fps in [30., 240.] {
            let mut g = on_controller();
            let frames = run(&mut g, fps, 0.01, 1.0, |_| stick(0.0), at(0.5, up(KeyCode::KeyW)));
            let acts = acted(&frames);
            assert_eq!(acts.len(), 1, "{fps} fps");
            let (t, a) = acts[0];
            assert_eq!(a, Act::Key { key: KeyCode::KeyW, still_down: true });
            // Within HOLD_BACK_SECS (and one frame) of the frame that read the key.
            let read = frames.iter().find(|(f, _)| *f >= 0.5).map_or(0.5, |(f, _)| *f);
            assert!(t - read <= HOLD_BACK_SECS + 1. / fps + 1e-4, "{fps} fps: acted {} ms after it was read", ms(t - read));
            assert!(!g.pad_prompts, "{fps} fps: prompts did not switch to keyboard");
            // Keyboard prompts: the next key acts at once.
            let out = g.step(1.01, true, &stick(0.0), &[up(KeyCode::KeyA)]);
            assert_eq!(out.passed, [KeyCode::KeyA]);
        }
    }

    #[test]
    fn a_quick_tap_still_acts_once() {
        for fps in [30., 240.] {
            let mut g = on_controller();
            let events = |a: f32, b: f32| {
                let mut v = vec![];
                if a < 0.5 && 0.5 <= b {
                    v.push(up(KeyCode::Space));
                }
                if a < 0.52 && 0.52 <= b {
                    v.push(Event::KeyUp(KeyCode::Space));
                }
                v
            };
            let acts = acted(&run(&mut g, fps, 0.01, 1.0, |_| stick(0.0), events));
            assert_eq!(acts.len(), 1, "{fps} fps");
            assert_eq!(acts[0].1, Act::Key { key: KeyCode::Space, still_down: false }, "{fps} fps");
        }
    }

    /// BUG-166059b4: a key let go in the very frame its hold-back ends acts once, for one frame. Acting as still down, it stayed pressed in
    /// the game for good (its release was already read), and the controller's B, which stands for the same Shift, could not close the BOXES.
    #[test]
    fn a_key_let_go_in_the_frame_its_hold_back_ends_acts_once_and_is_not_left_down() {
        for fps in [30., 60., 120., 240.] {
            let mut g = on_controller();
            let read = 0.5;
            assert!(g.step(read, true, &stick(0.0), &[up(KeyCode::ShiftLeft)]).act.is_empty(), "{fps} fps: acted at once");
            let mut t = read;
            let out = loop {
                t += 1. / fps;
                let ends = t - read >= HOLD_BACK_SECS;
                let out = g.step(t, true, &stick(0.0), if ends { &[Event::KeyUp(KeyCode::ShiftLeft)] } else { &[] });
                if ends {
                    break out;
                }
                assert!(out.act.is_empty(), "{fps} fps: acted before its hold-back ended");
            };
            assert_eq!(out.act, [Act::Key { key: KeyCode::ShiftLeft, still_down: false }], "{fps} fps: the key was let go in this frame");
            assert!(!g.pad_prompts, "{fps} fps: the key acted, so the prompts switch to keyboard");
        }
        // The same for a mouse button let go as its hold-back ends.
        let mut g = on_controller();
        g.step(0.5, true, &stick(0.0), &[Event::ButtonDown(MouseButton::Left)]);
        let out = g.step(0.5 + HOLD_BACK_SECS + 0.001, true, &stick(0.0), &[Event::ButtonUp(MouseButton::Left)]);
        assert_eq!(out.act, [Act::Button { button: MouseButton::Left, still_down: false }], "the button was let go in this frame");
    }

    #[test]
    fn copied_mouse_movement_during_a_look_does_nothing() {
        for fps in [30., 240.] {
            let mut g = on_controller();
            let frames = run(&mut g, fps, 0.01, 1.0, |_| look(0.8), |_, _| vec![Event::Motion(2000. / fps)]);
            assert!(frames.iter().all(|(_, o)| o.hold_motion), "{fps} fps: the camera got the copy");
            assert!(g.pad_prompts);
        }
    }

    #[test]
    fn a_slow_camera_pan_held_steady_keeps_the_controller_in_use() {
        // The right stick at 0.25 (turning the camera, past its 0.18) held
        // steady for 4 s, with copied mouse movement at 2000 px/s. The drift guard must not switch it off.
        for fps in [30., 240.] {
            let mut g = on_controller();
            let frames = run(&mut g, fps, 0.01, 4.0, |_| look(0.25), |_, _| vec![Event::Motion(2000. / fps)]);
            assert!(frames.iter().all(|(_, o)| o.hold_motion), "{fps} fps: the camera got the copied movement");
            assert!(g.pad_prompts, "{fps} fps: prompts flipped during a pan");
            assert!(acted(&frames).is_empty());
        }
    }

    #[test]
    fn a_small_mouse_bump_does_not_switch_but_a_real_move_does() {
        for fps in [30., 240.] {
            // One 3 px bump: no switch, at either frame rate.
            let mut g = on_controller();
            run(&mut g, fps, 0.01, 1.0, |_| stick(0.0), at(0.5, Event::Motion(3.)));
            assert!(g.pad_prompts, "{fps} fps: a 3 px bump switched the prompts");
            // 40 px over 40 ms: held back, then the prompts switch to keyboard.
            let mut g = on_controller();
            let per_frame = 40. / (0.04 * fps).max(1.);
            run(&mut g, fps, 0.01, 1.0, |_| stick(0.0), move |a, _| if (0.5..0.54).contains(&a) { vec![Event::Motion(per_frame)] } else { vec![] });
            assert!(!g.pad_prompts, "{fps} fps: moving the mouse did not switch the prompts");
        }
    }

    #[test]
    fn losing_focus_forgets_dropped_and_held_back_keys() {
        let mut g = on_controller();
        // E is dropped while the controller is in use; its release then happens in another window.
        assert_eq!(g.step(1.0, true, &stick(1.0), &[up(KeyCode::KeyE)]).drop_keys, [KeyCode::KeyE]);
        g.focus_lost();
        // Back in the game, the controller long still: the next E acts (held back first).
        let frames = run(&mut g, 240., 1.0, 2.0, |_| stick(0.0), at(1.6, up(KeyCode::KeyE)));
        assert_eq!(acted(&frames).len(), 1);
    }

    #[test]
    fn a_drifting_stick_stops_counting() {
        for fps in [30., 240.] {
            // The left stick rests at 0.15 (past TOUCH, under its walking level 0.35) for 3 s.
            let mut g = on_controller();
            run(&mut g, fps, 0.01, 3.0, |_| stick(0.15), |_, _| vec![]);
            let frames = run(&mut g, fps, 3.0, 3.5, |_| stick(0.15), at(3.1, up(KeyCode::KeyW)));
            assert_eq!(acted(&frames).len(), 1, "{fps} fps: the keyboard stayed locked out");
            assert!(!g.pad_prompts);
            // Moving it again counts at once.
            g.step(3.6, true, &stick(0.6), &[]);
            assert!(g.pad_prompts);
        }
    }

    #[test]
    fn keys_held_before_the_controller_keep_working_and_new_ones_wait_for_release() {
        let mut g = Gate { launched: true, ..Gate::default() };
        // Shift held on keyboard prompts acts at once.
        assert_eq!(g.step(0.1, true, &stick(0.0), &[up(KeyCode::ShiftLeft)]).passed, [KeyCode::ShiftLeft]);
        // The stick moves: Shift's repeats are not dropped (it was down before).
        let out = g.step(0.2, true, &stick(1.0), &[Event::KeyDown { key: KeyCode::ShiftLeft, repeat: true }]);
        assert!(out.drop_keys.is_empty());
        // A new key during use is dropped, and stays dropped until released even after the controller rests.
        assert_eq!(g.step(0.3, true, &stick(1.0), &[up(KeyCode::KeyE)]).drop_keys, [KeyCode::KeyE]);
        let out = g.step(1.0, true, &stick(0.0), &[Event::KeyDown { key: KeyCode::KeyE, repeat: true }]);
        assert_eq!(out.drop_keys, [KeyCode::KeyE]);
        g.step(1.1, true, &stick(0.0), &[Event::KeyUp(KeyCode::KeyE)]);
        let frames = run(&mut g, 240., 1.1, 1.6, |_| stick(0.0), at(1.3, up(KeyCode::KeyE)));
        assert_eq!(acted(&frames).len(), 1);
    }

    #[test]
    fn a_controller_at_launch_starts_on_controller_prompts_and_a_disconnect_ends_them() {
        let mut g = Gate::default();
        let out = g.step(0.05, true, &stick(0.0), &[]);
        assert!(g.pad_prompts && !out.trail.is_empty());
        g.step(5.0, false, &PadReading::default(), &[]);
        assert!(!g.pad_prompts);
        // No controller at launch: keyboard prompts.
        let mut k = Gate::default();
        k.step(0.05, false, &PadReading::default(), &[]);
        k.step(2.0, true, &stick(0.0), &[]);
        assert!(!k.pad_prompts);
    }
}
