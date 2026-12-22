//! The controls guide (BL-3250, 0.10.5): every control of the game, on pages in FireRed's order. FireRed's own guide
//! (oak_speech.c `ControlsGuide_*`, data/text/new_game_intro.inc) is three pages: page 1 says "The various buttons will
//! be explained in the order of their importance."; page 2 is the D-pad, A and B; page 3 is START, SELECT and L / R.
//! This game keeps those three pages with FireRed's words, then adds pages in the same plain style for what FireRed's GBA
//! has no button for (the field's extra keys, the camera and the screen, the battle's buttons) and for what is not built
//! yet (marked "soon", never shown as if it worked).
//!
//! The table here is the words and the order: which role a line is about, its words, and whether it works yet. The keys
//! and buttons a role is on are NOT here: they come from the game's own bindings (`bindings.rs`, checked against
//! `controller_routes.rs`), so a page can never name a button that does something else.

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
    /// OPTION.
    Option,
    /// Saving from the keyboard.
    Save,
    /// Hiding and showing the text box.
    TextBox,
    /// The HELP SYSTEM (FireRed's R button), opened in the field.
    Help,
    /// The team screen.
    Team,
    /// SELECT: FireRed's registered item.
    Select,
    /// The camera: the right stick or the mouse.
    Camera,
    /// The shoulder buttons turn the camera in the field.
    CameraTurn,
    /// The right stick clicked in: the camera back behind the player.
    CameraReset,
    /// The left stick held in: the game's speed.
    GameSpeed,
    /// The shoulder buttons change a screen's tab, pocket or box.
    Tabs,
    /// The battle's four moves.
    BattleMoves,
    BattleBall,
    BattleRun,
    /// The battle's POKéMON (the team chooser) and BAG.
    BattleTeam,
    BattleBag,
    /// Mega Evolving (MG-4), when the POKéMON in battle can.
    BattleMega,
    /// Fullscreen.
    Fullscreen,
    /// The ride button (D-565): it rides your POKeMON (or gets off), and only that; the BICYCLE is the BAG's and SELECT's.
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

/// One of the game's own lines as the player reads it (BUG-5cc668d8): where it names SELECT (the word alone, not DESELECT) it says `select`,
/// the button as the device in use names it (the game's `ride_field::select_name`: View or Create on a controller, N on the keyboard).
/// FireRed's own lines are FireRed's words and are not touched.
pub fn naming_select(text: &str, select: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("SELECT") {
        let before = rest[..at].chars().next_back();
        let after = rest[at + "SELECT".len()..].chars().next();
        let word = !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric);
        out.push_str(&rest[..at]);
        out.push_str(if word { select } else { "SELECT" });
        rest = &rest[at + "SELECT".len()..];
    }
    out.push_str(rest);
    out
}

const fn c(role: Role, words: Words) -> Control {
    Control { role, words, soon: false }
}
const fn soon(role: Role, words: Words) -> Control {
    Control { role, words, soon: true }
}

pub const PAGES: [Page; 7] = [
    Page { title: "CONTROLS", intro: Some(Words::FireRed("gControlsGuide_Text_Intro")), controls: &[] },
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
            c(Role::Select, Words::FireRed("gControlsGuide_Text_SelectButton")),
            c(Role::Tabs, Words::Own("Changes the tab, the pocket or the box on a screen. In FireRed's menu it asks for help.")),
        ],
    },
    Page {
        title: "IN THE FIELD",
        intro: None,
        controls: &[
            c(Role::Team, Words::Own("Opens the POKéMON screen with your team.")),
            c(Role::Ride, Words::Own("Ride your POKéMON, or get off. The BICYCLE is used from the BAG or SELECT.")),
            c(Role::Option, Words::Own("Opens OPTION from the field. On a controller, MENU leads to it.")),
            c(Role::Save, Words::Own("Saves at once. On a controller, SAVE is in the MENU.")),
            c(Role::TextBox, Words::Own("Hides the text box, or shows it again.")),
            c(Role::Help, Words::Own("Opens the HELP SYSTEM: what to do, how, and what a word means. MENU also leads to it.")),
        ],
    },
    Page {
        title: "THE CAMERA AND THE SCREEN",
        intro: None,
        controls: &[
            c(Role::Camera, Words::Own("Looks around. Off in OPTION: a fixed camera above.")),
            c(Role::CameraTurn, Words::Own("Turns the camera round you in the field.")),
            c(Role::CameraReset, Words::Own("Puts the camera back behind you.")),
            c(Role::GameSpeed, Words::Own("Held in for half a second, it changes the game's speed. Battles go faster too.")),
            c(Role::Fullscreen, Words::Own("Fills the screen, or goes back to a window.")),
        ],
    },
    Page {
        title: "IN A BATTLE",
        intro: None,
        controls: &[
            c(Role::BattleMoves, Words::Own("Picks the move in that place of the list.")),
            c(Role::BattleBall, Words::Own("Throws the selected POKé BALL.")),
            c(Role::BattleRun, Words::Own("Runs from a wild POKéMON.")),
            c(Role::BattleTeam, Words::Own("Opens your team to send in another POKéMON.")),
            c(Role::BattleBag, Words::Own("Opens the BAG.")),
            c(Role::BattleMega, Words::Own("Mega Evolves your POKéMON when it can: press it, then choose a move.")),
        ],
    },
    Page {
        title: "COMING SOON",
        intro: None,
        controls: &[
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
        // FireRed's first page is the overview: every button that works in the field.
        roles = vec![Role::Move, Role::A, Role::B, Role::Menu, Role::Tabs];
    }
    if roles.contains(&Role::B) {
        roles.push(Role::Run);
    }
    roles.dedup();
    roles
}

/// Every role of the game that works, once each: the controls the guide must name.
pub fn roles() -> Vec<Role> {
    let mut seen = Vec::new();
    for c in PAGES.iter().flat_map(|p| p.controls) {
        if !seen.contains(&c.role) {
            seen.push(c.role);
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
        for role in [Role::Fly, Role::TownMap] {
            let all: Vec<&Control> = PAGES.iter().flat_map(|p| p.controls).filter(|c| c.role == role).collect();
            assert!(!all.is_empty() && all.iter().all(|c| c.soon), "{role:?} is not built yet");
        }
    }

    /// BUG-5cc668d8: the game's own lines that name SELECT (the ride line: the BICYCLE is used from the BAG or SELECT) say the device's own
    /// button; DESELECT and FireRed's own lines are left as they are.
    #[test]
    fn the_game_s_own_lines_name_select_as_the_device_does() {
        let ride = PAGES.iter().flat_map(|p| p.controls).find(|c| c.role == Role::Ride).expect("the ride line").words;
        let Words::Own(text) = ride else { panic!("the ride line is the game's own") };
        assert!(text.contains("SELECT"), "the line names SELECT: {text}");
        for name in ["View", "Create", "N"] {
            let read = naming_select(text, name);
            assert!(read.ends_with(&format!("BAG or {name}.")) && !read.contains("SELECT"), "{read}");
        }
        assert_eq!(naming_select("DESELECT one. SELECT, then SELECTS.", "View"), "DESELECT one. View, then SELECTS.");
    }

    /// Nothing that is soon is lit on the drawing of the controller; the first page lights the main buttons.
    #[test]
    fn only_what_works_is_lit() {
        let last = PAGES.len() - 1;
        assert!(!lit(last).iter().any(|r| matches!(r, Role::Fly | Role::TownMap)));
        assert!(lit(3).contains(&Role::Ride), "the ride button works, so its page lights it");
        assert!(lit(0).contains(&Role::A) && lit(1).contains(&Role::Run));
    }
}
