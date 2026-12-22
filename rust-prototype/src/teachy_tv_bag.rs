//! The BAG a text lesson of the TEACHY TV demonstrates, as the POKe DUDE's hand drives it (item_menu.c InitPokedudeBag, Task_Bag_TeachyTvRegister and
//! Task_Bag_TeachyTvTMs): which pocket is up, where the list's cursor is, which item's menu is open and where its cursor is, what is on SELECT. Pure: the screen
//! that draws the BAG shows `Demo::view` (and plays `Demo::tick`'s sound); teachy_tv.rs `demo` is the script (frame of the task's clock, act).
use super::teachy_tv::{demo, DemoAct, Lesson, DEMO_BAG};

/// The pockets the demonstration bag fills, in the BAG's order (ITEMS, KEY ITEMS, POKe BALLS), each with its rows in the order AddBagItem put them in.
pub const POCKET_NAMES: [&str; 3] = ["ITEMS", "KEY ITEMS", "POKé BALLS"];
pub const POCKET_ROWS: [&[&str]; 3] = [&["ITEM_POTION", "ITEM_ANTIDOTE"], &["ITEM_TEACHY_TV", "ITEM_TM_CASE"], &["ITEM_POKE_BALL", "ITEM_GREAT_BALL", "ITEM_NEST_BALL"]];
/// A key item's menu (sContextMenuItems_Field[1]): USE, REGISTER, CANCEL.
pub const KEY_ITEM_MENU: [&str; 3] = ["USE", "REGISTER", "CANCEL"];

/// An open item menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub item: &'static str,
    pub actions: Vec<&'static str>,
    pub cursor: usize,
}

/// What the BAG shows at one moment of the demonstration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub pocket: usize,
    pub cursor: usize,
    pub menu: Option<Menu>,
    /// The item on SELECT (registeredItem).
    pub registered: Option<&'static str>,
    /// The BAG has been left (REGISTER's end: the player's own bag is back and the TV's text goes on).
    pub closed: bool,
    /// The TM CASE has been opened over the BAG (TMs' end: its two texts follow, tm_case.rs).
    pub tm_case: bool,
}

/// A lesson's demonstration: its clock (the task's data[8], a game frame each) and what it has done.
pub struct Demo {
    script: &'static [(u32, DemoAct)],
    frames: u32,
    view: View,
}

impl Demo {
    /// The BAG of a text lesson, on its first pocket with the cursor on the first row; None for a battle lesson (it has no BAG).
    pub fn new(lesson: Lesson) -> Option<Demo> {
        Some(Demo { script: demo(lesson)?, frames: 0, view: View { pocket: 0, cursor: 0, menu: None, registered: None, closed: false, tm_case: false } })
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    /// The BAG's last act is done: the flow goes on to the lesson's text.
    pub fn done(&self) -> bool {
        self.view.closed || self.view.tm_case
    }

    /// One game frame of the task. -> the sound hook the act plays, if any (`sound_hooks.rs`: `bag.pocket` is SE_BAG_POCKET, `bag.cursor` SE_BAG_CURSOR, `menu.cursor` SE_SELECT).
    pub fn tick(&mut self) -> Option<&'static str> {
        let at = self.frames;
        self.frames += 1;
        let act = self.script.iter().find(|(f, _)| *f == at).map(|(_, a)| *a)?;
        let rows = POCKET_ROWS[self.view.pocket].len();
        let v = &mut self.view;
        Some(match act {
            // SwitchPockets(taskId, 1, FALSE): the next pocket, its cursor where that pocket left it (the first row: nothing was moved there)
            DemoAct::NextPocket => {
                v.pocket = (v.pocket + 1) % POCKET_ROWS.len();
                v.cursor = 0;
                "bag.pocket"
            }
            // ListMenu_ProcessInput with DPAD_DOWN: a row down, not past the last
            DemoAct::ListDown => {
                v.cursor = (v.cursor + 1).min(rows - 1);
                "bag.cursor"
            }
            DemoAct::OpenMenuOn(item) => {
                debug_assert_eq!(POCKET_ROWS[v.pocket][v.cursor], item, "the menu opens on the highlighted item");
                v.menu = Some(Menu { item, actions: KEY_ITEM_MENU.to_vec(), cursor: 0 });
                "menu.cursor"
            }
            // Menu_MoveCursorNoWrapAround(1)
            DemoAct::MenuDown => {
                if let Some(m) = v.menu.as_mut() {
                    m.cursor = (m.cursor + 1).min(m.actions.len() - 1);
                }
                "menu.cursor"
            }
            DemoAct::Register => {
                v.registered = v.menu.take().map(|m| m.item);
                "menu.cursor"
            }
            DemoAct::CloseBag => {
                v.menu = None;
                v.closed = true;
                "menu.cursor"
            }
            DemoAct::OpenTmCase => {
                v.menu = None;
                v.tm_case = true;
                "menu.cursor"
            }
        })
    }
}

/// The TM CASE the TMs lesson opens (tm_case.c Pokedude_InitTMCase: the player's TMs put aside, TM01, TM03, TM09 and TM35 added, the cursor on the first).
pub const TM_ROWS: [&str; 4] = ["ITEM_TM01", "ITEM_TM03", "ITEM_TM09", "ITEM_TM35"];
/// POKEDUDE_INPUT_DELAY: a state waits until its timer passes 101.
pub const TM_DELAY: u32 = 101;

/// What the TM CASE's script (Task_Pokedude_Run) asks of the screen in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TmEvent {
    None,
    /// The list's cursor moved a row (DPAD_DOWN, DPAD_UP in ListMenu_ProcessInput, SE_SELECT).
    Moved,
    /// The POKe DUDE speaks: 1 gPokedudeText_TMTypes, 2 gPokedudeText_ReadTMDescription (the description window shaded meanwhile); `ack` goes on after A or B.
    Say(u8),
    /// State 21: the player's TMs are back and the screen is left.
    Done,
}

/// The TM CASE's own script, state by state as Task_Pokedude_Run runs it: a wait of 102 frames, three presses down and three up (each 102 frames), the first text,
/// a wait, three down and three up, the second text, the end. B ends it at once (state 21) at any state before.
pub struct TmCase {
    state: u32,
    timer: u32,
    pub cursor: usize,
}

impl TmCase {
    pub fn new() -> TmCase {
        TmCase { state: 0, timer: 0, cursor: 0 }
    }

    /// Waiting on A or B after a text.
    pub fn waiting_for_key(&self) -> bool {
        matches!(self.state, 10 | 20)
    }

    /// A or B after a text (states 10 and 20).
    pub fn ack(&mut self) {
        if self.waiting_for_key() {
            self.state += 1;
            self.timer = 0;
        }
    }

    /// B before the end (`tPokedudeState < 21`): the script jumps to its last state.
    pub fn interrupt(&mut self) {
        if self.state < 21 {
            self.state = 21;
        }
    }

    pub fn tick(&mut self) -> TmEvent {
        let wait = |t: &mut u32| {
            *t += 1;
            if *t > TM_DELAY {
                *t = 0;
                true
            } else {
                false
            }
        };
        match self.state {
            0 => {
                self.state = 1;
                TmEvent::None
            }
            1 | 11 => {
                if wait(&mut self.timer) {
                    self.state += 1;
                }
                TmEvent::None
            }
            2..=4 | 12..=14 | 5..=7 | 15..=17 => {
                let mut event = TmEvent::None;
                if self.timer == 0 {
                    let down = matches!(self.state, 2..=4 | 12..=14);
                    self.cursor = if down { (self.cursor + 1).min(TM_ROWS.len() - 1) } else { self.cursor.saturating_sub(1) };
                    event = TmEvent::Moved;
                }
                if wait(&mut self.timer) {
                    self.state += 1;
                }
                event
            }
            8 => {
                self.state = 10;
                TmEvent::Say(1)
            }
            18 => {
                self.state = 20;
                TmEvent::Say(2)
            }
            21 => {
                self.state = 22;
                TmEvent::Done
            }
            _ => TmEvent::None,
        }
    }

    pub fn done(&self) -> bool {
        self.state >= 22
    }

    /// The blue around the description window is darkened (tm_case.c SetDescriptionWindowShade): dark from the start (state 0) through the first text, lightened when
    /// A or B closes it (state 10), dark again for the second text (state 18, which says it and
    /// goes on to 20 in one frame: state 18 itself is still the last light frame).
    pub fn shaded(&self) -> bool {
        self.state <= 10 || self.state >= 20
    }
}

/// BeginNormalPaletteFade(PALETTES_ALL, 0, 0, 16, RGB_BLACK) and back: a fade between the TV and the BAG (and the BAG and the TM CASE) is 16 steps, one a game frame.
pub const FADE_FRAMES: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CurtainPhase {
    /// The TV fades to black; the BAG is not shown yet.
    Out(u32),
    /// The BAG fades in from black; the script's clock waits (`!gPaletteFade.active` in each Task_Bag_TeachyTv*).
    In(u32),
    Run,
    /// The BAG fades to black at the script's end (or on B).
    Leave(u32),
    Gone,
}

/// The black over the screen while the demonstration comes and goes: the TV fades out, the BAG fades in, the script runs, the BAG fades out.
pub struct Curtain {
    phase: CurtainPhase,
}

impl Curtain {
    /// The BAG's own start: the TV first fades out.
    pub fn from_tv() -> Curtain {
        Curtain { phase: CurtainPhase::Out(0) }
    }

    /// The TM CASE after the BAG: it fades in from black (the BAG's fade out was the one before it).
    pub fn fading_in() -> Curtain {
        Curtain { phase: CurtainPhase::In(0) }
    }

    pub fn tick(&mut self) {
        self.phase = match self.phase {
            CurtainPhase::Out(n) if n + 1 >= FADE_FRAMES => CurtainPhase::In(0),
            CurtainPhase::Out(n) => CurtainPhase::Out(n + 1),
            CurtainPhase::In(n) if n + 1 >= FADE_FRAMES => CurtainPhase::Run,
            CurtainPhase::In(n) => CurtainPhase::In(n + 1),
            CurtainPhase::Leave(n) if n + 1 >= FADE_FRAMES => CurtainPhase::Gone,
            CurtainPhase::Leave(n) => CurtainPhase::Leave(n + 1),
            p => p,
        };
    }

    /// The script's end (or B): the screen fades to black.
    pub fn leave(&mut self) {
        if !matches!(self.phase, CurtainPhase::Leave(_) | CurtainPhase::Gone) {
            self.phase = CurtainPhase::Leave(0);
        }
    }

    /// The script's clock may count.
    pub fn running(&self) -> bool {
        self.phase == CurtainPhase::Run
    }

    /// The BAG (or TM CASE) is the picture; false while the TV is still fading out.
    pub fn shows_bag(&self) -> bool {
        !matches!(self.phase, CurtainPhase::Out(_))
    }

    /// The fade is over and the screen is black: the next thing begins.
    pub fn gone(&self) -> bool {
        self.phase == CurtainPhase::Gone
    }

    /// How black the overlay is, 0 (clear) to 1 (black), in sixteenths.
    pub fn black(&self) -> f32 {
        match self.phase {
            CurtainPhase::Out(n) | CurtainPhase::Leave(n) => (n + 1) as f32 / FADE_FRAMES as f32,
            CurtainPhase::In(n) => 1. - (n + 1) as f32 / FADE_FRAMES as f32,
            CurtainPhase::Run => 0.,
            CurtainPhase::Gone => 1.,
        }
    }
}

/// What the demonstration shows now: the BAG, then (TMs) the TM CASE.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    Bag(View),
    TmCase { cursor: usize, shaded: bool },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_to(d: &mut Demo, frame: u32) -> Vec<(u32, &'static str)> {
        let mut heard = Vec::new();
        for f in 0..=frame {
            if let Some(s) = d.tick() {
                heard.push((f, s));
            }
        }
        heard
    }

    #[test]
    fn the_demonstration_bag_holds_the_seven_items_the_c_adds_in_its_pockets() {
        let rows: Vec<&str> = POCKET_ROWS.iter().flat_map(|p| p.iter().copied()).collect();
        let bag: Vec<&str> = DEMO_BAG.iter().map(|(i, _)| *i).collect();
        assert_eq!(rows, bag, "the pockets' rows are DEMO_BAG in order");
    }

    #[test]
    fn a_battle_lesson_has_no_bag() {
        assert!(Demo::new(Lesson::Battle).is_none() && Demo::new(Lesson::Status).is_none());
    }

    /// TMs: the bag stands on ITEMS until frame 102, then KEY ITEMS (the TEACHY TV), a row down at 204 (the TM CASE), its menu at 306, the TM CASE at 408.
    #[test]
    fn the_tms_bag_shows_each_act_at_its_frame() {
        let mut d = Demo::new(Lesson::Tms).unwrap();
        run_to(&mut d, 101);
        assert_eq!((d.view().pocket, d.view().cursor, d.view().menu.clone()), (0, 0, None), "ITEMS, the POTION, until 102");
        assert_eq!(d.tick(), Some("bag.pocket"));
        assert_eq!((d.view().pocket, d.view().cursor), (1, 0), "KEY ITEMS on the TEACHY TV");
        run_to_from(&mut d, 103, 203);
        assert_eq!(d.view().cursor, 0, "nothing moves between the acts");
        assert_eq!(d.tick(), Some("bag.cursor"));
        assert_eq!((d.view().pocket, d.view().cursor), (1, 1), "a row down: the TM CASE");
        run_to_from(&mut d, 205, 305);
        assert_eq!(d.tick(), Some("menu.cursor"));
        assert_eq!(d.view().menu, Some(Menu { item: "ITEM_TM_CASE", actions: vec!["USE", "REGISTER", "CANCEL"], cursor: 0 }), "its menu opens on USE");
        assert!(!d.done());
        run_to_from(&mut d, 307, 407);
        assert_eq!(d.tick(), Some("menu.cursor"));
        assert!(d.done() && d.view().tm_case && d.view().menu.is_none() && !d.view().closed, "the TM CASE opens over it");
        assert_eq!(d.view().registered, None, "nothing was put on SELECT");
    }

    #[test]
    fn the_whole_tms_run_plays_four_sounds_at_the_scripts_frames_and_ends_on_the_tm_case() {
        let mut d = Demo::new(Lesson::Tms).unwrap();
        assert_eq!(run_to(&mut d, 500), vec![(102, "bag.pocket"), (204, "bag.cursor"), (306, "menu.cursor"), (408, "menu.cursor")]);
        assert!(d.done());
    }

    /// REGISTER: the same bag put the TEACHY TV on SELECT (its menu's second row), then two rows down (the second is the last) and out.
    #[test]
    fn the_register_bag_puts_the_teachy_tv_on_select_then_goes_down_the_list_and_leaves() {
        let mut d = Demo::new(Lesson::Register).unwrap();
        let heard = run_to(&mut d, 714);
        assert_eq!(heard.iter().map(|h| h.0).collect::<Vec<_>>(), vec![102, 204, 306, 408, 510, 612, 714]);
        let mut d = Demo::new(Lesson::Register).unwrap();
        run_to(&mut d, 204);
        assert_eq!(d.view().menu.as_ref().map(|m| (m.item, m.cursor)), Some(("ITEM_TEACHY_TV", 0)));
        run_to_from(&mut d, 205, 306);
        assert_eq!(d.view().menu.as_ref().map(|m| m.cursor), Some(1), "REGISTER");
        run_to_from(&mut d, 307, 408);
        assert_eq!((d.view().registered, d.view().menu.clone()), (Some("ITEM_TEACHY_TV"), None));
        run_to_from(&mut d, 409, 612);
        assert_eq!(d.view().cursor, 1, "down to the TM CASE, and no further");
        run_to_from(&mut d, 613, 714);
        assert!(d.done() && d.view().closed && !d.view().tm_case);
    }

    fn run_to_from(d: &mut Demo, from: u32, to: u32) {
        for _ in from..=to {
            d.tick();
        }
    }

    /// The TM CASE's script: 102 frames of waiting, then a press every 102 frames (down x3, up x3), the first text, 102 frames, three down and three up, the second text.
    #[test]
    fn the_tm_case_script_moves_a_row_every_102_frames_and_speaks_twice() {
        let mut c = TmCase::new();
        let mut log: Vec<(u32, TmEvent, usize)> = Vec::new();
        let mut f = 0;
        while !c.done() && f < 5000 {
            let e = c.tick();
            if e != TmEvent::None {
                log.push((f, e, c.cursor));
                if matches!(e, TmEvent::Say(_)) {
                    assert!(c.waiting_for_key());
                    c.ack();
                }
            }
            f += 1;
        }
        let kinds: Vec<_> = log.iter().map(|l| (l.1, l.2)).collect();
        use TmEvent::*;
        assert_eq!(kinds, vec![(Moved, 1), (Moved, 2), (Moved, 3), (Moved, 2), (Moved, 1), (Moved, 0), (Say(1), 0), (Moved, 1), (Moved, 2), (Moved, 3), (Moved, 2), (Moved, 1), (Moved, 0), (Say(2), 0), (Done, 0)]);
        // state 0 takes the first frame, state 1 waits 102 frames, then a press at the first frame of each of the states that follow, 102 frames apart
        assert_eq!(log[0].0, 1 + 102, "the first press after the first frame and 102 of waiting");
        assert_eq!(log[1].0 - log[0].0, 102);
        assert_eq!(log[5].0 - log[4].0, 102);
    }

    #[test]
    fn a_text_waits_for_a_key_and_b_ends_the_script_from_any_state_before_the_last() {
        let mut c = TmCase::new();
        let mut f = 0;
        while !matches!(c.tick(), TmEvent::Say(1)) {
            f += 1;
            assert!(f < 3000);
        }
        for _ in 0..500 {
            assert_eq!(c.tick(), TmEvent::None, "nothing moves while the first text waits on A or B");
        }
        c.interrupt();
        assert_eq!(c.tick(), TmEvent::Done, "B: the bag of the player, TMs and all, is restored at once");
        assert!(c.done());
        let mut d = TmCase::new();
        d.tick();
        d.interrupt();
        assert_eq!(d.tick(), TmEvent::Done, "and from the very start");
    }

    /// SetDescriptionWindowShade: 1 at state 0 and again at state 8 (the first text), 0 when A or B closes it (state 10), 1 at state 18 (the second text).
    #[test]
    fn the_description_window_is_shaded_through_the_first_text_light_between_and_shaded_for_the_second() {
        let mut c = TmCase::new();
        let mut shade = Vec::new();
        let mut f = 0;
        while !c.done() && f < 5000 {
            let e = c.tick();
            shade.push((f, c.shaded(), e));
            if matches!(e, TmEvent::Say(_)) {
                assert!(c.shaded(), "shaded while he speaks");
                c.ack();
            }
            f += 1;
        }
        let first_say = shade.iter().position(|s| s.2 == TmEvent::Say(1)).unwrap();
        let second_say = shade.iter().position(|s| s.2 == TmEvent::Say(2)).unwrap();
        assert!(shade[..=first_say].iter().all(|s| s.1), "dark from the start through the first text");
        assert!(shade[first_say + 1..second_say].iter().all(|s| !s.1), "light between the texts, while the cursor moves");
        assert!(shade[second_say..].iter().all(|s| s.1), "dark again for the second text");
    }

    #[test]
    fn the_tm_case_holds_the_four_tms_the_c_adds() {
        assert_eq!(TM_ROWS, ["ITEM_TM01", "ITEM_TM03", "ITEM_TM09", "ITEM_TM35"]);
    }

    #[test]
    fn the_curtain_fades_the_tv_out_the_bag_in_runs_the_script_and_fades_the_bag_out_in_16_frames_each() {
        let mut c = Curtain::from_tv();
        assert!(!c.shows_bag() && !c.running());
        let mut blacks = vec![c.black()];
        for _ in 0..FADE_FRAMES - 1 {
            c.tick();
            blacks.push(c.black());
        }
        assert!(!c.shows_bag(), "the TV is still on screen on the 16th step of its fade");
        assert!((blacks[0] - 1. / 16.).abs() < 1e-6 && (blacks[15] - 1.).abs() < 1e-6 && blacks.windows(2).all(|w| w[1] > w[0]), "black comes up a sixteenth a frame: {blacks:?}");
        c.tick();
        assert!(c.shows_bag() && !c.running(), "the BAG is up, fading in: the script's clock waits");
        let mut clear = vec![c.black()];
        for _ in 0..FADE_FRAMES - 1 {
            c.tick();
            clear.push(c.black());
        }
        assert!(clear.windows(2).all(|w| w[1] < w[0]) && clear[15] == 0.);
        c.tick();
        assert!(c.running() && c.black() == 0., "the script runs on a clear screen");
        for _ in 0..1000 {
            c.tick();
        }
        assert!(c.running(), "it stays until the script ends");
        c.leave();
        assert!(!c.running() && c.shows_bag());
        for _ in 0..FADE_FRAMES - 1 {
            c.tick();
            assert!(!c.gone());
        }
        c.tick();
        assert!(c.gone() && c.black() == 1.);
    }

    #[test]
    fn the_tm_case_fades_in_without_the_tv_fading_out_first() {
        let mut c = Curtain::fading_in();
        assert!(c.shows_bag() && !c.running());
        for _ in 0..FADE_FRAMES {
            c.tick();
        }
        assert!(c.running());
    }
}
