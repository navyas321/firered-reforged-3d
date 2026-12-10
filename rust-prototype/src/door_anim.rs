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

/// GetDoorSoundEffect (field_door.c 495-502): SE_DOOR for DOOR_SOUND_NORMAL, SE_SLIDING_DOOR for DOOR_SOUND_SLIDING (the sliding doors of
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
                (79, Event::Release),                   // case 8 counts from frame 46: the 14th count (frame 59) closes the door (59 to 78); case 9 sees it shut at 79
            ]
        );
    }
}
