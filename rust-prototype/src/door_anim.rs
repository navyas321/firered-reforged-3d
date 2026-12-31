//! FireRed's door animation, in game frames, as the decomp counts them (row door-opening-animation).
//!
//! A warp door (MB_WARP_DOOR) opens when the player walks into it from the south and closes behind him; arriving through one, the
//! door opens, he walks out and it closes. The numbers are field_door.c's (the four steps of 4 + 1 frames) and the two warp tasks of
//! field_fadetransition.c (Task_DoorWarp 743-784, Task_ExitDoor 317-400). This module is the state and the order of events only: it
//! draws nothing and plays nothing; the caller shows `Door::open_amount`, plays the `Event` sounds, walks the player and fades the
//! screen, and tells the machine when his walk has ended.
//!
//! The decomp runs each task once per game frame, the warp task (priority 10) before the door task (priority 80); a door task
//! created in a frame runs in the same frame. `frame` here does the same, in that order.

/// A step of a door's animation is `duration` 4 in every table (field_door.c 185-215), drawn at counter 0 and left when the counter
/// reaches `duration` (AnimateDoorFrame 372-385): five game frames.
pub const STEP_FRAMES: u32 = 4 + 1;
/// Every door animation has four steps (sDoorAnimFrames_OpenSmall/OpenLarge/CloseSmall/CloseLarge, field_door.c 185-215).
pub const STEPS: u32 = 4;
/// So an opening or a closing takes this many game frames, the door task being active all of them.
pub const ANIMATION_FRAMES: u32 = STEP_FRAMES * STEPS;
/// Task_ExitDoor case 6 (field_fadetransition.c 342-349): the door opens when this many frames have counted after the fade-in began.
pub const EXIT_OPEN_AFTER: u32 = 25;
/// Task_ExitDoor case 8 (field_fadetransition.c 359-366): the door closes when this many frames have counted since he began to walk out.
pub const EXIT_CLOSE_AFTER: u32 = 14;
/// The only metatile behavior whose door is animated (MetatileBehavior_IsWarpDoor_2, metatile_behavior.c 118-124; MB_WARP_DOOR,
/// metatile_behaviors.h 81). MB_CAVE_DOOR (0x60, MetatileBehavior_IsNonAnimDoor) and every other warp are not.
pub const MB_WARP_DOOR: u16 = 0x69;
pub const MB_CAVE_DOOR: u16 = 0x60;

/// Whether a warp of this metatile behavior has its door animated.
pub fn animates(behavior: u16) -> bool {
    behavior == MB_WARP_DOOR
}

/// GetDoorSoundEffect (field_door.c 510-516): SE_DOOR for DOOR_SOUND_NORMAL, SE_SLIDING_DOOR for DOOR_SOUND_SLIDING (the sliding doors of
/// sDoorGraphics, 250-290: the shops' and Silph Co.'s glass doors, the Safari Zone's, the elevators', the cable club's, the teleporter's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorSound {
    Normal,
    Sliding,
}

/// Where a door is in its animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    Closed,
    /// FieldAnimateDoorOpen: `frame` frames of the task have run (0 to ANIMATION_FRAMES - 1).
    Opening(u32),
    Open,
    Closing(u32),
}

impl Door {
    /// Whether the door task is active (FieldIsDoorAnimationRunning).
    pub fn running(self) -> bool {
        matches!(self, Door::Opening(_) | Door::Closing(_))
    }
    /// The step of the animation that is drawn, 0 (shut) to 3 (open): an opening draws 0, 1, 2, 3, a closing 3, 2, 1, 0
    /// (the tables' tile offsets), five frames each.
    pub fn step(self) -> u32 {
        match self {
            Door::Closed => 0,
            Door::Opening(f) => f / STEP_FRAMES,
            Door::Open => STEPS - 1,
            Door::Closing(f) => STEPS - 1 - f / STEP_FRAMES,
        }
    }
    /// How far open the drawn step is, 0.0 to 1.0 (step / 3).
    pub fn open_amount(self) -> f32 {
        self.step() as f32 / (STEPS - 1) as f32
    }
    /// How far open the door is moving, 0.0 to 1.0, evenly through the twenty frames of the animation: a door with its own motion (a leaf's keys,
    /// `leaf_pose`) is drawn at every frame, between FireRed's four steps; the steps' own frames and the sounds are unchanged.
    pub fn motion_amount(self) -> f32 {
        match self {
            Door::Closed => 0.0,
            Door::Opening(f) => f as f32 / ANIMATION_FRAMES as f32,
            Door::Open => 1.0,
            Door::Closing(f) => 1.0 - f as f32 / ANIMATION_FRAMES as f32,
        }
    }
    /// One frame of the door task: draws the step, counts, and ends after the last step's fifth frame (Task_AnimateDoor).
    fn tick(&mut self) {
        *self = match *self {
            Door::Opening(f) if f + 1 == ANIMATION_FRAMES => Door::Open,
            Door::Opening(f) => Door::Opening(f + 1),
            Door::Closing(f) if f + 1 == ANIMATION_FRAMES => Door::Closed,
            Door::Closing(f) => Door::Closing(f + 1),
            d => d,
        };
    }
}

/// Where a door panel is while the door is `amount` open (`Door::open_amount`), from the panel's own box and the way it faces (lead's
/// decision D-1005, row door-opening-animation): a normal door turns 90 degrees INWARD, away from the player outside, about the vertical
/// edge on its LEFT as seen from outside; a sliding door slides along the wall by its full width. Cells: x east, z south; `out` is the
/// unit step from the building to the player outside (south door (0, 1), north (0, -1), east (1, 0), west (-1, 0)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelBox {
    /// The middle of the panel's box, x and z.
    pub centre: (f32, f32),
    /// Half its size along x and along z.
    pub half: (f32, f32),
}

/// The unit step to the left of a viewer standing outside, who looks along `-out`: a south door (looked at from the south, northwards)
/// has west on its left.
pub fn left_of(out: (i32, i32)) -> (i32, i32) {
    (-out.1, out.0)
}

impl PanelBox {
    /// The panel's width: its size along the wall (x for a door facing north or south, z for one facing east or west).
    pub fn width(&self, out: (i32, i32)) -> f32 {
        if out.1 != 0 { self.half.0 * 2.0 } else { self.half.1 * 2.0 }
    }
    /// The hinge: the middle of the vertical edge on the left as seen from outside.
    pub fn hinge(&self, out: (i32, i32)) -> (f32, f32) {
        let l = left_of(out);
        let w = self.width(out) / 2.0;
        (self.centre.0 + l.0 as f32 * w, self.centre.1 + l.1 as f32 * w)
    }
}

/// A turn about the vertical axis through `pivot`: a point p goes to pivot + (dx cos + dz sin, -dx sin + dz cos), (dx, dz) = p - pivot, which
/// is a rotation about +y by the angle whose cosine and sine these are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    pub pivot: (f32, f32),
    pub cos: f32,
    pub sin: f32,
}

impl Swing {
    pub fn apply(&self, p: (f32, f32)) -> (f32, f32) {
        let (dx, dz) = (p.0 - self.pivot.0, p.1 - self.pivot.1);
        (self.pivot.0 + dx * self.cos + dz * self.sin, self.pivot.1 - dx * self.sin + dz * self.cos)
    }
}

/// A normal door `amount` open (0.0 shut, 1.0 fully open). The free edge, on the right as seen from outside, swings to the inside: the
/// angle is +90 degrees about +y for every facing (the pivot is what differs), and the ends are exact: 0 is no turn, 1 an exact quarter.
pub fn swing(out: (i32, i32), panel: &PanelBox, amount: f32) -> Swing {
    assert!((0.0..=1.0).contains(&amount), "door_anim::swing: the door is {amount} open, which is not between 0 (shut) and 1 (open)");
    let (cos, sin) = if amount == 0.0 {
        (1.0, 0.0)
    } else if amount == 1.0 {
        (0.0, 1.0)
    } else {
        let a = amount * std::f32::consts::FRAC_PI_2;
        (a.cos(), a.sin())
    };
    Swing { pivot: panel.hinge(out), cos, sin }
}

/// A sliding door `amount` open: it moves along the wall towards its left (as seen from outside) by its full width times `amount`.
pub fn slide(out: (i32, i32), panel: &PanelBox, amount: f32) -> (f32, f32) {
    let l = left_of(out);
    assert!((0.0..=1.0).contains(&amount), "door_anim::slide: the door is {amount} open, which is not between 0 (shut) and 1 (open)");
    let by = panel.width(out) * amount;
    (l.0 as f32 * by, l.1 as f32 * by)
}

/// Where a door panel's node stands and how far it is turned, `amount` open: the node's own origin `origin` (x, z on the map) goes to `at`
/// and the node is turned `yaw` about +y (radians, the sense of `Swing`). A normal door is `swing` (turned about the hinge, the quarter turn
/// at 1.0); a sliding door is `slide` (not turned).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelPose {
    pub at: (f32, f32),
    pub yaw: f32,
}

pub fn pose(sliding: bool, out: (i32, i32), panel: &PanelBox, origin: (f32, f32), amount: f32) -> PanelPose {
    if sliding {
        let by = slide(out, panel, amount);
        PanelPose { at: (origin.0 + by.0, origin.1 + by.1), yaw: 0.0 }
    } else {
        let s = swing(out, panel, amount);
        PanelPose { at: s.apply(origin), yaw: s.sin.atan2(s.cos) }
    }
}

/// How a door leaf stands at `frame` of its motion: turned `turn` radians about +y and moved `shift` (the glb's units), from where it is laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafPose {
    pub turn: f32,
    pub shift: [f32; 3],
}

/// The pose of a leaf whose file keys are `keys` (frame, turn, shift) when the door is `amount` open (0.0 shut, 1.0 open) of a motion that is `length`
/// frames long: between two keys evenly, the first key's before the first, the last key's after the last; a leaf with no keys stands.
pub fn leaf_pose(keys: &[(f32, f32, [f32; 3])], length: f32, amount: f32) -> LeafPose {
    let at = |k: &(f32, f32, [f32; 3])| LeafPose { turn: k.1, shift: k.2 };
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return LeafPose { turn: 0.0, shift: [0.0; 3] } };
    let frame = amount.clamp(0.0, 1.0) * length;
    if frame <= first.0 {
        return at(first);
    }
    for pair in keys.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if frame <= b.0 {
            let w = if b.0 > a.0 { (frame - a.0) / (b.0 - a.0) } else { 1.0 };
            return LeafPose { turn: a.1 + (b.1 - a.1) * w, shift: [0, 1, 2].map(|i| a.2[i] + (b.2[i] - a.2[i]) * w) };
        }
    }
    at(last)
}

/// What the caller does in the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// PlaySE of the door's sound.
    Sound(DoorSound),
    /// ObjectEventSetHeldMovement: he walks one step this way (north into the door, south out of it).
    Walk(Way),
    /// SetPlayerVisibility(FALSE) / (TRUE).
    Hide,
    Show,
    /// WarpFadeOutScreen and the hand-over to the warp itself (Task_Teleport2Warp): the door's part is over, the map may change.
    FadeOutAndWarp,
    /// UnfreezeObjectEvents, UnlockPlayerFieldControls: the arrival is over.
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    North,
    South,
}

/// Task_DoorWarp: walking into a warp door. (case 0) the objects freeze, the sound plays and the door opens; (1) when it has opened he walks
/// one step north; (2) when he stands still again the door closes behind him and he is not drawn; (3) when it has closed, (4) the screen
/// fades out and the warp begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entering {
    pub door: Door,
    case: u8,
    sound: DoorSound,
    done: bool,
}

impl Entering {
    pub fn new(sound: DoorSound) -> Self {
        Entering { door: Door::Closed, case: 0, sound, done: false }
    }
    /// Whether the warp may complete: only after the door has opened, he has walked in and the door has closed (case 4 ran).
    pub fn warp_may_complete(&self) -> bool {
        self.done
    }
    /// One game frame. `still`: he stands still (walkrun_is_standing_still): the caller's walk has ended. At most one event.
    pub fn frame(&mut self, still: bool) -> Option<Event> {
        let mut out = None;
        // The warp task first (priority 10) ...
        match self.case {
            0 => {
                self.door = Door::Opening(0);
                out = Some(Event::Sound(self.sound));
                self.case = 1;
            }
            1 if !self.door.running() => {
                out = Some(Event::Walk(Way::North));
                self.case = 2;
            }
            2 if still => {
                self.door = Door::Closing(0);
                out = Some(Event::Hide);
                self.case = 3;
            }
            3 if !self.door.running() => self.case = 4,
            4 => {
                out = Some(Event::FadeOutAndWarp);
                self.done = true;
                self.case = 5;
            }
            _ => {}
        }
        // ... then the door task (80), which a task created this frame also gets.
        if self.door.running() {
            self.door.tick();
        }
        out
    }
}

/// Task_ExitDoor (cases 5 to 9): arriving through a warp door. The player is hidden and the screen fades in; 25 frames later the door
/// opens; when it has opened he is shown and walks one step south; 14 frames after that the door closes; when the fade, his walk and the
/// door are all over the objects unfreeze.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exiting {
    pub door: Door,
    case: u8,
    sound: DoorSound,
    opened_after: u32,
    closed_after: u32,
    done: bool,
}

impl Exiting {
    pub fn new(sound: DoorSound) -> Self {
        Exiting { door: Door::Closed, case: 5, sound, opened_after: 0, closed_after: 0, done: false }
    }
    /// Whether he has been shown and set walking out: what is left is the door.
    pub fn walked_out(&self) -> bool {
        self.case >= 8 || self.done
    }
    /// Whether the field is his again (the Release event came).
    pub fn released(&self) -> bool {
        self.done
    }
    /// One game frame. `fade_done`: FieldFadeTransitionBackgroundEffectIsFinished; `still`: walkrun_is_standing_still.
    /// The events of the frame, in the order the task does them (he is shown and walks out in one frame).
    pub fn frame(&mut self, fade_done: bool, still: bool) -> Vec<Event> {
        let mut out = Vec::new();
        match self.case {
            5 => {
                out.push(Event::Hide);
                self.case = 6;
            }
            6 => {
                self.opened_after += 1;
                if self.opened_after == EXIT_OPEN_AFTER {
                    self.door = Door::Opening(0);
                    out.push(Event::Sound(self.sound));
                    self.case = 7;
                }
            }
            7 if !self.door.running() => {
                out.push(Event::Show);
                out.push(Event::Walk(Way::South));
                self.case = 8;
            }
            8 => {
                // The count of case 8 starts the frame after he is shown.
                self.closed_after += 1;
                if self.closed_after == EXIT_CLOSE_AFTER {
                    self.door = Door::Closing(0);
                    self.case = 9;
                }
            }
            9 if fade_done && still && !self.door.running() => {
                // The case only hands on (field_fadetransition.c 369-374): the field is his in the next frame's case 4.
                self.case = 4;
            }
            4 => {
                // UnfreezeObjectEvents, UnlockPlayerFieldControls, DestroyTask (field_fadetransition.c 397-400).
                out.push(Event::Release);
                self.done = true;
                self.case = 10;
            }
            _ => {}
        }
        if self.door.running() {
            self.door.tick();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_door_opens_in_four_steps_of_five_frames_and_stays_open() {
        let mut d = Door::Opening(0);
        let mut steps = Vec::new();
        let mut frames = 0;
        while d.running() {
            steps.push(d.step());
            d.tick();
            frames += 1;
        }
        assert_eq!(frames, 20, "the door task is active twenty frames");
        assert_eq!(steps, [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3]);
        assert_eq!(d, Door::Open);
        assert_eq!(d.step(), 3, "DrawOpenedDoor draws the last frame of the open table");
        assert_eq!(d.open_amount(), 1.0);
    }

    #[test]
    fn a_door_closes_the_steps_back_in_the_same_time() {
        let mut d = Door::Closing(0);
        let mut steps = Vec::new();
        while d.running() {
            steps.push(d.step());
            d.tick();
        }
        assert_eq!(steps, [3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0]);
        assert_eq!(d, Door::Closed);
        assert_eq!(d.open_amount(), 0.0);
    }

    #[test]
    fn only_the_warp_door_is_animated() {
        assert!(animates(0x69) && !animates(MB_CAVE_DOOR), "a cave door is MetatileBehavior_IsNonAnimDoor");
        for arrow in [0x62, 0x63, 0x64, 0x65, 0x6f] {
            assert!(!animates(arrow), "an arrow warp or a stair has no door: {arrow:#x}");
        }
    }

    /// Runs Task_DoorWarp with a walk of `walk` frames (held movement set in a frame; he is still again `walk` frames later) and
    /// returns (frame of each event, frame the warp may complete).
    fn enter(walk: u32) -> (Vec<(u32, Event)>, u32) {
        let mut e = Entering::new(DoorSound::Normal);
        let mut events = Vec::new();
        let mut walking_since: Option<u32> = None;
        for f in 0..400 {
            let still = walking_since.is_some_and(|w| f >= w + walk);
            if let Some(ev) = e.frame(still) {
                if ev == Event::Walk(Way::North) {
                    walking_since = Some(f);
                }
                events.push((f, ev));
            }
            if e.warp_may_complete() {
                return (events, f);
            }
        }
        panic!("the warp never completed: {events:?}");
    }

    #[test]
    fn walking_into_a_door_goes_frame_by_frame_as_task_door_warp_does() {
        let (events, done) = enter(16);
        assert_eq!(
            events,
            [
                (0, Event::Sound(DoorSound::Normal)),   // case 0: the sound and the door opens (frames 0 to 19 of the door task)
                (20, Event::Walk(Way::North)),          // case 1: the door task is over; he walks one step
                (36, Event::Hide),                      // case 2: he is still again 16 frames later; the door closes (frames 36 to 55), he is not drawn
                (57, Event::FadeOutAndWarp),            // case 3 sees the door closed at 56; case 4 runs the frame after
            ]
        );
        assert_eq!(done, 57);
    }

    #[test]
    fn a_warp_through_a_door_cannot_complete_before_the_open_step_ends() {
        let mut e = Entering::new(DoorSound::Sliding);
        for f in 0..20 {
            assert!(!e.warp_may_complete(), "frame {f}");
            assert_ne!(e.frame(true), Some(Event::FadeOutAndWarp), "even a player standing still waits for the door: frame {f}");
            assert!(e.door.running() || f == 19);
        }
        assert_eq!(e.door, Door::Open, "the opening has ended in frame 19");
        assert!(!e.warp_may_complete());
        // However the walk goes, the close and the fade come after: at least 20 + 1 + 20 frames from the first.
        for walk in [1, 8, 16] {
            let (events, done) = enter(walk);
            let walk_at = events.iter().find(|(_, ev)| *ev == Event::Walk(Way::North)).unwrap().0;
            let hide_at = events.iter().find(|(_, ev)| *ev == Event::Hide).unwrap().0;
            assert!(walk_at >= ANIMATION_FRAMES, "he does not step before the door is open (walk {walk})");
            assert!(hide_at >= walk_at + walk, "the door closes when his step has ended (walk {walk})");
            assert!(done >= hide_at + ANIMATION_FRAMES, "the warp waits for the door to close (walk {walk})");
        }
    }

    #[test]
    fn arriving_through_a_door_goes_frame_by_frame_as_task_exit_door_does() {
        let mut x = Exiting::new(DoorSound::Normal);
        let mut events = Vec::new();
        let mut walking_since: Option<u32> = None;
        let mut f = 0;
        while !x.released() {
            let still = match walking_since {
                Some(w) => f >= w + 16,
                None => true,
            };
            for ev in x.frame(true, still) {
                if ev == Event::Walk(Way::South) {
                    walking_since = Some(f);
                }
                events.push((f, ev));
            }
            f += 1;
            assert!(f < 400, "never released: {events:?}");
        }
        assert_eq!(
            events,
            [
                (0, Event::Hide),                       // case 5
                (25, Event::Sound(DoorSound::Normal)),  // case 6: the 25th count opens the door (frames 25 to 44)
                (45, Event::Show),                      // case 7: the door task is over: he is shown and walks one step south
                (45, Event::Walk(Way::South)),
                (80, Event::Release),                   // case 8 counts from frame 46: the 14th count (frame 59) closes the door (59 to 78); case 9 sees it shut at 79 and case 4 frees him at 80
            ]
        );
    }

    /// Task_ExitDoor case 9 also waits for `!FuncIsActiveTask(Task_BarnDoorWipe)` (field_fadetransition.c 369): case 5 starts the outward wipe
    /// (DoOutwardBarnDoorWipe, field_screen_effect.c 241-245) on the frame 0. Its frames, by the decomp's own numbers, are over long before the door
    /// is shut (frame 79), so the wait never holds the task: the test counts them.
    #[test]
    fn the_barn_door_wipe_of_the_arrival_is_over_before_case_9_can_pass() {
        // Task_BarnDoorWipe (field_screen_effect.c 275-310): frame 0 state 0, frame 1 state 1 makes the child, the child runs from that frame
        // (priority 80, after the parent in the pass), the parent sees it gone on the frame after its last and ends on the next.
        // Task_BarnDoorWipeChild (330-349), outward (tDirection 1): lhs = 120 - offset; the task ends on the run that sees lhs < 0; otherwise
        // the offset grows by 4 while lhs < 90 and by 2 otherwise (field_screen_effect.c 345-348).
        let (mut offset, mut child_frames) = (0i32, 0u32);
        loop {
            child_frames += 1;
            if 120 - offset < 0 {
                break;
            }
            offset += if 120 - offset < 90 { 4 } else { 2 };
        }
        assert_eq!(child_frames, 40, "the child ends on its 40th run");
        // The child's first run is frame 1, its last frame 40; the parent's state 2 sees it gone on frame 41, state 3 ends it on 42.
        let wipe_ends = 1 + (child_frames - 1) + 2;
        assert_eq!(wipe_ends, 42);
        assert!(wipe_ends < 79, "the wipe is over before the door is shut at frame 79");
    }

    const FACINGS: [((i32, i32), &str); 4] = [((0, 1), "south"), ((0, -1), "north"), ((1, 0), "east"), ((-1, 0), "west")];
    // A door 2 wide and 3 deep (a thin slab would hide a wrong axis): its box around (10, 20).
    fn panel_for(out: (i32, i32)) -> PanelBox {
        if out.1 != 0 { PanelBox { centre: (10.0, 20.0), half: (1.0, 0.1) } } else { PanelBox { centre: (10.0, 20.0), half: (0.1, 1.0) } }
    }

    #[test]
    fn a_door_turns_inward_about_its_left_edge_for_each_facing() {
        for (out, name) in FACINGS {
            let p = panel_for(out);
            let left = left_of(out);
            let hinge = p.hinge(out);
            // the hinge is the edge on the left as seen from outside: west of a south door, south of an east door
            assert_eq!(hinge, (10.0 + left.0 as f32, 20.0 + left.1 as f32), "{name}");
            let free = (10.0 - left.0 as f32, 20.0 - left.1 as f32);
            let open = swing(out, &p, 1.0).apply(free);
            // fully open: the free edge stands one width inside from the hinge, away from the player, never towards him
            assert_eq!(open, (hinge.0 - 2.0 * out.0 as f32, hinge.1 - 2.0 * out.1 as f32), "{name}: the free edge is inside");
            assert_eq!(swing(out, &p, 1.0).apply(hinge), hinge, "{name}: the hinge stays");
            let half = swing(out, &p, 0.5).apply(free);
            let inside = (half.0 - hinge.0) * -(out.0 as f32) + (half.1 - hinge.1) * -(out.1 as f32);
            assert!(inside > 0.0, "{name}: halfway it is already inside, never in the player's side");
        }
        // the pivot differs between facings: a south door and an east door do not turn about the same point
        assert_ne!(panel_for((0, 1)).hinge((0, 1)), panel_for((1, 0)).hinge((1, 0)));
    }

    #[test]
    fn a_door_open_by_nothing_is_where_it_stands_and_open_by_all_is_an_exact_quarter_turn() {
        for (out, name) in FACINGS {
            let p = panel_for(out);
            let corner = (10.0 + 1.0, 20.0 + 1.0);
            assert_eq!(swing(out, &p, 0.0).apply(corner), corner, "{name}: shut is exactly where the model stands");
            assert_eq!(slide(out, &p, 0.0), (0.0, 0.0), "{name}");
            let s = swing(out, &p, 1.0);
            assert_eq!((s.cos, s.sin), (0.0, 1.0), "{name}: exactly a quarter");
        }
    }

    #[test]
    fn a_sliding_door_goes_along_the_wall_by_its_full_width_towards_the_left_of_each_facing() {
        let want = [((0, 1), (-2.0, 0.0)), ((0, -1), (2.0, 0.0)), ((1, 0), (0.0, 2.0)), ((-1, 0), (0.0, -2.0))];
        for (out, by) in want {
            let p = panel_for(out);
            assert_eq!(slide(out, &p, 1.0), by, "facing {out:?}: its whole width, along the wall");
            assert_eq!(slide(out, &p, 0.5), (by.0 / 2.0, by.1 / 2.0));
        }
    }

    #[test]
    #[should_panic(expected = "door_anim::slide: the door is 2 open, which is not between 0 (shut) and 1 (open)")]
    fn a_sliding_door_more_than_open_stops_by_name() {
        slide((0, 1), &panel_for((0, 1)), 2.0);
    }

    #[test]
    #[should_panic(expected = "door_anim::swing: the door is -0.5 open, which is not between 0 (shut) and 1 (open)")]
    fn a_swinging_door_less_than_shut_stops_by_name() {
        swing((0, 1), &panel_for((0, 1)), -0.5);
    }
}

#[cfg(test)]
mod pose_tests {
    use super::*;
    use std::f32::consts::{FRAC_1_SQRT_2 as H, FRAC_PI_2, FRAC_PI_4};

    fn near(a: (f32, f32), b: (f32, f32)) {
        assert!((a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5, "{a:?} is not {b:?}");
    }

    /// A made door for each way out: its box is one cell wide along the wall and 0.2 deep, centred at (10, 5); its node's origin is the
    /// right-hand edge as seen from outside (a single door's origin is its right-hand hinge). Cells: x east, z south.
    /// (out, box half, origin, the hinge, where the origin goes at a quarter turn: the panel opens to the inside)
    const FACINGS: [((i32, i32), (f32, f32), (f32, f32), (f32, f32), (f32, f32)); 4] = [
        ((0, 1), (0.5, 0.1), (10.5, 5.0), (9.5, 5.0), (9.5, 4.0)),    // a south door: out is south, its hinge on the west, it opens to the north
        ((0, -1), (0.5, 0.1), (9.5, 5.0), (10.5, 5.0), (10.5, 6.0)),  // a north door opens to the south
        ((1, 0), (0.1, 0.5), (10.0, 4.5), (10.0, 5.5), (9.0, 5.5)),   // an east door opens to the west
        ((-1, 0), (0.1, 0.5), (10.0, 5.5), (10.0, 4.5), (11.0, 4.5)), // a west door opens to the east
    ];

    #[test]
    fn a_hinged_door_turns_a_quarter_inward_about_its_left_edge_for_each_facing_at_0_half_and_1() {
        for (out, half, origin, hinge, open) in FACINGS {
            let panel = PanelBox { centre: (10.0, 5.0), half };
            assert_eq!(panel.hinge(out), hinge, "the hinge, facing {out:?}");
            let shut = pose(false, out, &panel, origin, 0.0);
            assert_eq!((shut.at, shut.yaw), (origin, 0.0), "shut: nothing moves, facing {out:?}");
            let full = pose(false, out, &panel, origin, 1.0);
            assert_eq!(full.yaw, FRAC_PI_2);
            assert_eq!(full.at, open, "fully open, facing {out:?}");
            // half open: an eighth of a turn about the hinge, cos 45 of the way out from the shut spot plus sin 45 of the way round to the open one
            let mid = pose(false, out, &panel, origin, 0.5);
            assert!((mid.yaw - FRAC_PI_4).abs() < 1e-6);
            let d = (open.0 - hinge.0, open.1 - hinge.1);
            near(mid.at, (hinge.0 + (origin.0 - hinge.0) * H + d.0 * H, hinge.1 + (origin.1 - hinge.1) * H + d.1 * H));
        }
    }

    #[test]
    fn a_sliding_door_goes_its_full_width_along_the_wall_to_its_left_for_each_facing_at_0_half_and_1() {
        // (out, box half, the step along the wall to the left as seen from outside)
        for (out, half, left) in [((0, 1), (0.5, 0.1), (-1.0, 0.0)), ((0, -1), (0.5, 0.1), (1.0, 0.0)), ((1, 0), (0.1, 0.5), (0.0, 1.0)), ((-1, 0), (0.1, 0.5), (0.0, -1.0))] {
            let panel = PanelBox { centre: (10.0, 5.0), half };
            for (amount, by) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)] {
                let p = pose(true, out, &panel, (10.0, 5.0), amount);
                assert_eq!(p.at, (10.0 + left.0 * by, 5.0 + left.1 * by), "sliding, facing {out:?}, amount {amount}");
                assert_eq!(p.yaw, 0.0, "a sliding door is never turned");
            }
        }
    }

    #[test]
    fn a_door_with_its_own_motion_is_drawn_at_every_frame_between_the_steps_and_ends_where_the_steps_end() {
        let drawn: Vec<f32> = (0..ANIMATION_FRAMES).map(|f| Door::Opening(f).motion_amount()).collect();
        assert!(drawn.windows(2).all(|w| w[1] > w[0]), "every frame moves: {drawn:?}");
        assert_eq!((Door::Closed.motion_amount(), Door::Open.motion_amount(), Door::Opening(0).motion_amount(), Door::Closing(0).motion_amount()), (0.0, 1.0, 0.0, 1.0));
        let back: Vec<f32> = (0..ANIMATION_FRAMES).map(|f| Door::Closing(f).motion_amount()).collect();
        assert!(back.windows(2).all(|w| w[1] < w[0]) && back[ANIMATION_FRAMES as usize - 1] > 0.0, "{back:?}");
    }

    #[test]
    fn a_leaf_stands_as_laid_shut_is_the_files_pose_open_and_evenly_between_two_keys() {
        let keys = [(0.0, 0.0, [0.0; 3]), (10.0, -1.0, [2.0, 0.0, 0.0])];
        assert_eq!(leaf_pose(&keys, 10.0, 0.0), LeafPose { turn: 0.0, shift: [0.0; 3] });
        assert_eq!(leaf_pose(&keys, 10.0, 1.0), LeafPose { turn: -1.0, shift: [2.0, 0.0, 0.0] });
        assert_eq!(leaf_pose(&keys, 10.0, 0.25), LeafPose { turn: -0.25, shift: [0.5, 0.0, 0.0] });
        let three = [(0.0, 0.0, [0.0; 3]), (5.0, 1.0, [0.0; 3]), (10.0, 1.0, [0.0; 3])];
        assert_eq!(leaf_pose(&three, 10.0, 0.25).turn, 0.5, "between the first two keys");
        assert_eq!(leaf_pose(&three, 10.0, 0.75).turn, 1.0, "between the last two");
        assert_eq!(leaf_pose(&[], 10.0, 1.0), LeafPose { turn: 0.0, shift: [0.0; 3] }, "no keys: it stands");
    }
}
