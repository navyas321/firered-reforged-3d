//! The controls guide (BL-3250, 0.10.5): every control of the game, on pages in FireRed's order. FireRed's own guide
//! (oak_speech.c `ControlsGuide_*`, data/text/new_game_intro.inc) is three pages: page 1 says "The various buttons will
//! be explained in the order of their importance."; page 2 is the D-pad, A and B; page 3 is START, SELECT and L / R.
//! This game keeps those three pages with FireRed's words, then adds two in the same plain style for what FireRed's
//! GBA has no button for (the camera, the shoulder buttons' tabs, the battle's buttons, fullscreen) and for what is
//! not built yet (marked "soon", never shown as if it worked).
//!
//! The table here is the one source: which role a line is about, its words (FireRed's by label, or ours), and whether it
//! works yet. The screens name each role's button for the device in use (`welcome_screen.rs`), the keyboard's, an Xbox
//! or a PlayStation controller's, so a page can never name a button that does something else.

/// What a line of the guide is about: a thing the player does, whatever button it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// Walking: the D-pad or the left stick, WASD or the arrows.
    Move,
    A,
    B,
    /// Hold B to run.
    Run,
    /// The menu: START.
    Menu,
    /// SELECT: FireRed's registered item (not built yet).
    Select,
    /// The camera: the right stick or the mouse.
    Camera,
    /// The shoulder buttons change a screen's tab, pocket or box.
    Tabs,
    /// The battle's four moves.
    BattleMoves,
    /// The battle's ball and run.
    BattleBallRun,
    /// Fullscreen: a long press of the controller's View, or F.
    Fullscreen,
    /// Riding the BICYCLE (not built yet).
    Ride,
    /// Flying up and down (not built yet).
    Fly,
    /// The TOWN MAP (not built yet).
    TownMap,
}

/// Where a line's words come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    /// FireRed's text by its label (data/intro.json).
    FireRed(&'static str),
    /// This game's own, in the same plain style.
    Own(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub role: Role,
    pub words: Words,
    /// Not built yet: shown with a "soon" mark.
    pub soon: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    /// The top bar's title: FireRed's "CONTROLS" on its pages, ours after them.
    pub title: &'static str,
    /// The words above the lines, if the page has any (FireRed's page 1 only).
    pub intro: Option<Words>,
    pub controls: &'static [Control],
}

const fn c(role: Role, words: Words) -> Control {
    Control { role, words, soon: false }
}
const fn soon(role: Role, words: Words) -> Control {
    Control { role, words, soon: true }
}

pub const PAGES: [Page; 5] = [
    Page {
        title: "CONTROLS",
        intro: Some(Words::FireRed("gControlsGuide_Text_Intro")),
        controls: &[],
    },
    Page {
        title: "CONTROLS",
        intro: None,
        controls: &[
            c(Role::Move, Words::FireRed("gControlsGuide_Text_DPad")),
            c(Role::A, Words::FireRed("gControlsGuide_Text_AButton")),
            c(Role::B, Words::FireRed("gControlsGuide_Text_BButton")),
            c(Role::Run, Words::Own("Hold it while you move to run.")),
        ],
    },
    Page {
        title: "CONTROLS",
        intro: None,
        controls: &[
            c(Role::Menu, Words::FireRed("gControlsGuide_Text_StartButton")),
            soon(Role::Select, Words::FireRed("gControlsGuide_Text_SelectButton")),
            c(Role::Tabs, Words::Own("Changes the tab, the pocket or the box on a screen. In FireRed's menu it asks for help.")),
        ],
    },
    Page {
        title: "ALSO IN THIS GAME",
        intro: None,
        controls: &[
            c(Role::Camera, Words::Own("Looks around. Off in OPTION: a fixed camera above.")),
            c(Role::BattleMoves, Words::Own("In a battle: picks the move in that place of the list.")),
            c(Role::BattleBallRun, Words::Own("In a battle: throws a POKé BALL, and runs from a wild POKéMON.")),
            c(Role::Fullscreen, Words::Own("Fills the screen, or goes back to a window.")),
        ],
    },
    Page {
        title: "COMING SOON",
        intro: None,
        controls: &[
            soon(Role::Select, Words::Own("Uses the item registered to it, as in FireRed.")),
            soon(Role::Ride, Words::Own("Rides the BICYCLE.")),
            soon(Role::Fly, Words::Own("Flies up and down.")),
            soon(Role::TownMap, Words::Own("Opens the TOWN MAP.")),
        ],
    },
];

/// The roles a page lights on the controller's drawing: the buttons it speaks of that work.
pub fn lit(page: usize) -> Vec<Role> {
    let p = &PAGES[page.min(PAGES.len() - 1)];
    let mut roles: Vec<Role> = p.controls.iter().filter(|c| !c.soon).map(|c| c.role).collect();
    if page == 0 {
        // FireRed's first page is the overview: every button that works.
        roles = vec![Role::Move, Role::A, Role::B, Role::Menu, Role::Tabs];
    }
    if roles.contains(&Role::B) {
        roles.push(Role::Run);
    }
    roles.dedup();
    roles
}

/// Every role of the game, once each: the controls the guide must name.
pub fn roles() -> Vec<Role> {
    let mut all: Vec<Role> = PAGES.iter().flat_map(|p| p.controls.iter().map(|c| c.role)).collect();
    all.extend([Role::Move, Role::A, Role::B, Role::Run, Role::Menu, Role::Camera, Role::Tabs]);
    let mut seen = Vec::new();
    for r in all {
        if !seen.contains(&r) {
            seen.push(r);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FireRed's three pages come first with FireRed's words and in its order (oak_speech.c: page 1 the overview, page 2
    /// D-pad, A, B; page 3 START, SELECT, L / R), and everything not built yet carries the mark.
    #[test]
    fn firered_s_pages_come_first_and_what_is_not_built_is_marked_soon() {
        let words = |p: usize| PAGES[p].controls.iter().map(|c| c.words).collect::<Vec<_>>();
        assert_eq!(PAGES[0].intro, Some(Words::FireRed("gControlsGuide_Text_Intro")));
        assert_eq!(
            words(1)[..3],
            [Words::FireRed("gControlsGuide_Text_DPad"), Words::FireRed("gControlsGuide_Text_AButton"), Words::FireRed("gControlsGuide_Text_BButton")]
        );
        assert_eq!(words(2)[..2], [Words::FireRed("gControlsGuide_Text_StartButton"), Words::FireRed("gControlsGuide_Text_SelectButton")]);
        for role in [Role::Select, Role::Ride, Role::Fly, Role::TownMap] {
            let all: Vec<&Control> = PAGES.iter().flat_map(|p| p.controls).filter(|c| c.role == role).collect();
            assert!(!all.is_empty() && all.iter().all(|c| c.soon), "{role:?} is not built yet");
        }
        for role in [Role::Move, Role::A, Role::B, Role::Run, Role::Menu, Role::Camera, Role::Tabs, Role::BattleMoves, Role::BattleBallRun, Role::Fullscreen] {
            assert!(PAGES.iter().flat_map(|p| p.controls).any(|c| c.role == role && !c.soon), "{role:?} works and is on a page");
        }
    }

    /// Nothing that is soon is lit on the drawing of the controller; the first page lights the main buttons.
    #[test]
    fn only_what_works_is_lit() {
        assert!(!lit(4).iter().any(|r| matches!(r, Role::Ride | Role::Fly | Role::TownMap | Role::Select)));
        assert!(lit(0).contains(&Role::A) && lit(1).contains(&Role::Run));
    }
}
