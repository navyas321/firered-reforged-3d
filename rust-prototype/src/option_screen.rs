//! OPTION in the new look (menu look step L2's last part; designs BL-2961 section 5, BL-2871 5.6): a slate
//! header with the groups as tabs, the group's rows as list rows with the value on the right, and the help
//! line explaining the highlighted row. Up and down move in the group; LB / RB (Q / E) change the group;
//! left, right or A (Space / Enter) change the value; B (Tab / Esc) closes it and the start menu comes back.
//! Every row is a switch the game already had, changed through the same key handler, so every setting
//! keeps its `config.ini` line. Rows the designs add that the game does not have yet (text speed, battle
//! scenes, game speed, volumes, changing keys) come with their own items.
use super::gamepad::Pad;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;

/// One row: the key the settings handler reads, the row's name and its help line.
pub(super) struct Row {
    pub key: KeyCode,
    pub label: &'static str,
    pub help: &'static str,
}

const fn row(key: KeyCode, label: &'static str, help: &'static str) -> Row {
    Row { key, label, help }
}

/// The groups in order, each with its rows. The first row of the whole list is where OPTION opens.
pub(super) const GROUPS: [(&str, &[Row]); 7] = [
    ("GAME", &[
        row(KeyCode::KeyO, "BATTLE STYLE", "SHIFT: when a trainer's POKéMON faints, you may change POKéMON before the next. SET: you may not."),
        row(KeyCode::KeyJ, "ENCOUNTER STYLE", "OVERWORLD: wild POKéMON are seen walking, and touching one starts a battle. RANDOM: FireRed's encounters as you walk."),
        row(KeyCode::KeyZ, "GAME SPEED", "How fast the game runs: 1x, 2x or 4x. Each time the game starts it is 1x."),
    ]),
    ("RULES", &[
        // BL-3218: the PRESET row first, pinned on top; then every rule, in the order of SECTIONS (a section's rows together).
        row(KeyCode::F13, "PRESET", "MODERN or FIRERED ORIGINAL sets every rule below at once; changing one shows CUSTOM."),
        // BATTLES
        row(KeyCode::F16, "MODERN BATTLES", "ON: battles as in today's games: moves physical or special by themselves; today's stats, numbers and types. OFF: FireRed's."),
        // D-297 (RULES ES-1).
        row(KeyCode::F25, "EXP. SHARE", "ON: Pokémon in your team that did not battle get half the EXP. OFF: as in FireRed, only a Pokémon holding the EXP. SHARE."),
        // BL-3151 (AB-1): each ability in the form it has in today's games, or FireRed's own.
        row(KeyCode::F26, "ABILITIES", "MODERN: abilities work as in today's games. FIRERED: as in FireRed."),
        // MG-1: Mega Evolution in battle (the KEY STONE and a held MEGA STONE), or none.
        row(KeyCode::F33, "MEGA EVOLUTION", "ON: with the KEY STONE, a POKéMON holding its MEGA STONE can Mega Evolve once in a battle. OFF: as in FireRed, stones do nothing and nobody Mega Evolves."),
        // The Modern rows (RULES-modern-mechanics section 4): FireRed's badge boosts in battle, or none as in today's games.
        row(KeyCode::F7, "BADGE STAT BOOSTS", "ON: as in FireRed, the badges raise your POKéMON's stats by a tenth in battle. OFF: as in today's games, a badge boosts nothing."),
        // MO-26 (step O2): FULL with Modern, PLAIN with FireRed original, OFF by the player's own choice.
        row(KeyCode::Convert, "BATTLE SCENES", "FULL: moves play with their big moments (a camera, a pause at the hit, a wind-up). PLAIN: each move plays at its own pace, nothing added. OFF: no move animation, as FireRed's BATTLE SCENE OFF."),
        // BC-24: the battle camera moves slowly round the battle and follows a move, or stands still.
        row(KeyCode::NonConvert, "BATTLE CAMERA", "DYNAMIC: the camera moves slowly round the battle while the game waits, and follows a move. STATIC: it stands still and moves only as it always did."),
        // CATCHING. D-253 (CT-6a): the newest generation's catch, or FireRed's own.
        row(KeyCode::F27, "CATCH FORMULA", "MODERN: a catch is worked out as in the newest games, with critical captures. FIRERED: FireRed's own formula."),
        // CT-3: FireRed's nickname question after every catch, or none.
        row(KeyCode::F30, "NICKNAME AFTER A CATCH", "ON: as in FireRed, after every catch the game asks whether to give the POKéMON a nickname. OFF: no question; a nickname can be given from the POKéMON screen."),
        // BL-3276: today's games' free PREMIER BALL for every ten POKé BALLS bought, or FireRed's plain purchase.
        row(KeyCode::F31, "FREE PREMIER BALL", "ON: buying ten POKé BALLS at a time throws in a PREMIER BALL for every ten, as in today's games. OFF: as in FireRed, you get only what you buy."),
        // BAG. The Modern rows (RULES-modern-mechanics section 4): today's games' item rules, or FireRed's.
        row(KeyCode::F2, "TMS NOT USED UP", "ON: a TM teaches its move and stays in your BAG, as in today's games. OFF: as in FireRed, a TM is used up."),
        row(KeyCode::F3, "NO BAG LIMIT", "ON: a BAG pocket takes as many kinds of item as you find, as in today's games. OFF: as in FireRed, a pocket has a fixed number of places."),
        row(KeyCode::F4, "REPEL: USE ANOTHER", "ON: when a REPEL wears off and you hold another, the game asks whether to use it, as in today's games. OFF: as in FireRed, it only says it wore off."),
        // TEAM
        row(KeyCode::F14, "BOXES FROM THE MENU", "BOXES on the POKéMON screen; a box keeps HP, status and PP. Off: the PC, which heals."),
        row(KeyCode::F15, "MOVE MEMORY", "ON: on a POKéMON's MOVES page, A can make it remember any move it has known or could know by its level, or forget one. OFF: neither."),
        // FV-2: the Alolan forms (and their traders in the POKéMON CENTERs), or FireRed's Kanto kinds alone.
        row(KeyCode::F32, "REGIONAL FORMS", "ON: as in the newest games, some POKéMON have an ALOLAN form, found with traders in the POKéMON CENTERs. OFF: as in FireRed, none; the ones you have keep working."),
        // THE FIELD. BL-3217: FireRed's poison on the field (every fifth step, with its sound and mosaic), or none.
        row(KeyCode::F28, "POISON IN THE FIELD", "ON: as in FireRed, a poisoned POKéMON loses 1 HP every few steps, with a sound and a screen flicker, and may faint. OFF: walking never hurts."),
        // SZ-6 (0.18.0): wild Pokemon's size and aura, or every wild Pokemon average.
        row(KeyCode::F10, "WILD SIZE AND AURA", "ON: as in Let's Go, wild POKéMON are XS to XL: the largest glow red, the smallest blue, and give 4 times the EXP (S and L 1.5). OFF: all average, as in FireRed."),
        // 0.19.0 TA-1, TA-2: how trainers and wild POKéMON choose their moves.
        row(KeyCode::KanaMode, "TRAINERS", "SMART: a trainer thinks as its class would (a Gym Leader plans, a Youngster sometimes errs), using FireRed's own decision scripts and never reading your moves. ORIGINAL: exactly FireRed's trainers."),
        row(KeyCode::IntlYen, "WILD POKEMON", "SENSIBLE: a wild POKéMON still picks at random but never a move that cannot work this turn. ORIGINAL: as in FireRed, any move at random."),
        // 0.20.0 (TD-1): the game's own clock, the PC's, or FireRed's midday that never ends.
        row(KeyCode::F9, "DAY AND NIGHT", "GAME TIME: one day lasts an hour of play, and the sun and sky follow it. PC CLOCK: the PC's hour. ALWAYS DAY: as in FireRed, always midday."),
        // MT-1 (0.25.0): Let's Go's Master Trainers after the Hall of Fame, or none.
        row(KeyCode::F6, "MASTER TRAINERS", "ON: after the HALL OF FAME, a MASTER TRAINER of each POKéMON kind waits in Kanto for a one-POKéMON duel. OFF: as in FireRed, none."),
        // SAVING
        row(KeyCode::F17, "AUTOSAVE", "Keeps a second copy of your progress after each battle, heal and new area. SAVE is not affected."),
        // BREEDING (BR-6, ST-13, HA-15): FireRed's Day Care at Four Island, or the later games' rules for the egg, each its own row.
        row(KeyCode::F35, "EGG NATURE", "ON: as in today's games, an EVERSTONE held by a parent passes its nature to the egg. OFF: as in FireRed, the egg's nature is random."),
        row(KeyCode::Lang1, "EGG IVS", "ON: as in today's games, a DESTINY KNOT held by a parent passes five of its IVs to the egg. OFF: as in FireRed, three IVs pass, always."),
        row(KeyCode::Lang2, "EGG MOVES FROM THE MOTHER", "ON: as in today's games, the egg's moves are chosen from the mother's egg moves too. OFF: as in FireRed, only the father's pass."),
        row(KeyCode::Lang3, "EGG BALL", "ON: as in today's games, the egg is in the mother's BALL (a MASTER BALL becomes a POKé BALL). OFF: as in FireRed, always a POKé BALL."),
        row(KeyCode::Lang4, "EGG ABILITY", "ON: as in today's games, a hidden ability can pass to the egg, most often from the mother. OFF: as in FireRed, none passes."),
        row(KeyCode::Lang5, "EGG CYCLES", "ON: as in today's games, a FLAME BODY or MAGMA ARMOR in your team halves the steps an egg needs to hatch. OFF: as in FireRed, no ability does."),
        // TEXT (FireRed's own OPTION row, TEXT SPEED): how fast a line prints in the talk box and the battle message box.
        row(KeyCode::IntlRo, "TEXT SPEED", "SLOW, MID, FAST or INSTANT: how fast a line prints in a box. Press A to print it fast, and keep holding it. MID is FireRed's own; FAST with the modern rules."),
    ]),
    ("DISPLAY", &[
        row(KeyCode::KeyF, "FULLSCREEN", "Fill the screen, or play in a window."),
        row(KeyCode::KeyH, "LET'S GO SHADING", "Soft light and outlines in the style of Let's Go."),
        row(KeyCode::KeyK, "EFFECTS", "Bloom and haze."),
        row(KeyCode::KeyG, "3D BATTLE STAGE", "Battles on a 3D stage with models. Off: the flat battle screen."),
        // BL-3098 (D-255): read once at start; the game never changes it by itself.
        row(KeyCode::F20, "GPU PREPROCESSING", "Turn it OFF if the game closes with an error as it starts."),
        // DENSE PARTICLES (F34, 0.11.0 L7) has no row until the particles show in a battle (the library's emitters are made but not drawn there yet):
        // the setting stays off, and only an old settings file can turn it on.
    ]),
    ("CONTROLS", &[
        row(KeyCode::Digit3, "CAMERA WITH THE MOUSE OR STICK", "Look around with the mouse or the right stick. Off: a fixed camera above."),
        row(KeyCode::Digit1, "CAMERA TURNS WITH YOU", "The camera turns to follow the way you walk."),
        row(KeyCode::Digit5, "MOVE FREELY", "Walk in any direction. Off: tile by tile, as in FireRed."),
        row(KeyCode::Digit4, "DIAGONAL STEPS", "Tile by tile, also step diagonally."),
        row(KeyCode::Digit2, "SMOOTH MOVEMENT", "Glide between tiles instead of stepping."),
    ]),
    ("SOUND", &[
        row(KeyCode::Digit7, "MUSIC", "FireRed's music, made at Setup from your own FireRed file."),
        row(KeyCode::F21, "MUSIC VOLUME", "How loud the music is, 0 to 10. A Pokémon's cry turns it down for a moment, as in FireRed."),
        row(KeyCode::F22, "SOUND VOLUME", "How loud FireRed's sound effects, fanfares and cries are, 0 to 10. They are made at Setup from your own FireRed file."),
    ]),
    ("HELP", &[
        // BL-3250 (IN-4): the controls guide of a new game, read again.
        row(KeyCode::F29, "CONTROLS GUIDE", "Every button of the game, on the pages a new game opens with. Back with B."),
        row(KeyCode::KeyU, "I'M STUCK", "Go back to the last place you healed. Nothing is lost."),
        row(KeyCode::F18, "RETURN TO TITLE", "Back to the first screen. You are asked whether to save first."),
        row(KeyCode::F19, "REPORT A PROBLEM", "Saves a picture and the details of this moment. Nothing is sent by itself."),
    ]),
    ("ADVANCED", &[
        // PA-5 (0.9.0 C-3): people walk by their own FireRed movement either way; this row keeps only the scenes.
        row(KeyCode::KeyM, "MAP SCENES", "Scenes start by themselves on the map: events where you step, trainers who see you."),
        row(KeyCode::KeyL, "LET'S GO SCENERY", "Trees, grass and houses drawn as 3D models."),
        row(KeyCode::Digit6, "FIRERED TILE TEXTURES", "Ground drawn with FireRed's own tiles."),
        row(KeyCode::KeyV, "LET'S GO PLAYER MODEL", "Your character drawn as a 3D model."),
        row(KeyCode::KeyT, "TRAINER MODELS", "People drawn as 3D models."),
        row(KeyCode::KeyP, "POKéMON MODELS", "POKéMON drawn as 3D models."),
        row(KeyCode::KeyA, "CHARACTER ANIMATIONS", "People and POKéMON move as they walk."),
    ]),
];

/// Said under a row whose new value waits for the next start (GPU PREPROCESSING, BL-3098).
pub(super) const TAKES_EFFECT: &str = "This takes effect the next time you start the game.";

/// The help line for the highlighted row: its own help, and once its value differs from the one the game
/// started with, the line that the change waits for the next start.
pub(super) fn help_for(row: &Row, changed_since_start: bool) -> String {
    if changed_since_start { TAKES_EFFECT.to_string() } else { row.help.to_string() }
}

/// Rows that do something once instead of switching: no ON / OFF is shown.
pub(super) const ACTIONS: [KeyCode; 4] = [KeyCode::KeyU, KeyCode::F18, KeyCode::F29, KeyCode::F19];

/// Whether the row at `i` does something once (an action) and holds no value: only A, Space or Enter runs it; Left and Right change values, so they do nothing here.
pub(super) fn is_action(i: usize) -> bool {
    ACTIONS.contains(&at(i).key)
}
/// Rows on screen at once (the ADVANCED group scrolls).
pub(super) const ROWS_SHOWN: usize = 7;

/// The group of rows with the PRESET row on top.
const RULES_GROUP: &str = "RULES";
/// Rules shown under the PRESET row at once (the rest scrolls). Six do not fit under the headings: a window of six rules
/// can carry five headings, and the page's height holds the PRESET row, six rows, four headings and the scroll line.
pub(super) const RULES_SHOWN: usize = 5;
/// The headings of the RULES page and the rules under each, in the order the rows are in.
pub(super) const SECTIONS: [(&str, &[&str]); 8] = [
    ("BATTLES", &["MODERN BATTLES", "EXP. SHARE", "ABILITIES", "MEGA EVOLUTION", "BADGE STAT BOOSTS", "BATTLE SCENES", "BATTLE CAMERA"]),
    ("CATCHING", &["CATCH FORMULA", "NICKNAME AFTER A CATCH", "FREE PREMIER BALL"]),
    ("BAG", &["TMS NOT USED UP", "NO BAG LIMIT", "REPEL: USE ANOTHER"]),
    ("TEAM", &["BOXES FROM THE MENU", "MOVE MEMORY", "REGIONAL FORMS"]),
    ("THE FIELD", &["POISON IN THE FIELD", "WILD SIZE AND AURA", "TRAINERS", "WILD POKEMON", "DAY AND NIGHT", "MASTER TRAINERS"]),
    ("SAVING", &["AUTOSAVE"]),
    ("BREEDING", &["EGG NATURE", "EGG IVS", "EGG MOVES FROM THE MOTHER", "EGG BALL", "EGG ABILITY", "EGG CYCLES"]),
    ("TEXT", &["TEXT SPEED"]),
];
fn section_of(label: &str) -> Option<&'static str> {
    SECTIONS.iter().find(|(_, rows)| rows.contains(&label)).map(|(name, _)| *name)
}

/// A rule's value as a switch (the PRESET row and the other pages' rows are not rules).
fn rule_value(label: &str, r: firered_native_prototype::core::Rules) -> Option<bool> {
    Some(match label {
        "BOXES FROM THE MENU" => r.boxes_from_menu,
        "MOVE MEMORY" => r.remember_moves,
        "MODERN BATTLES" => r.split,
        "AUTOSAVE" => r.autosave(),
        "CATCH FORMULA" => r.catch_formula(),
        "EXP. SHARE" => r.exp_share(),
        "ABILITIES" => r.abilities(),
        "POISON IN THE FIELD" => r.poison_in_field(),
        "NICKNAME AFTER A CATCH" => r.nickname_after_catch(),
        "FREE PREMIER BALL" => r.premier_ball_bonus(),
        "TMS NOT USED UP" => r.tms_kept(),
        "NO BAG LIMIT" => r.bag_unlimited(),
        "REPEL: USE ANOTHER" => r.repel_again(),
        "REGIONAL FORMS" => r.regional_forms(),
        "MEGA EVOLUTION" => r.mega_evolution(),
        "EGG NATURE" => r.egg_nature(),
        "EGG IVS" => r.egg_ivs(),
        "EGG MOVES FROM THE MOTHER" => r.egg_mother_moves(),
        "EGG BALL" => r.egg_ball(),
        "EGG ABILITY" => r.egg_ability(),
        "EGG CYCLES" => r.egg_cycles(),
        "MASTER TRAINERS" => r.master_trainers(),
        "BADGE STAT BOOSTS" => r.badge_boost(),
        "WILD SIZE AND AURA" => r.wild_size(),
        "TRAINERS" => r.smart_trainers(),
        "WILD POKEMON" => r.sensible_wild(),
        // The row has three values; the dot and the CUSTOM comparison ask whether it is Modern's (GAME TIME).
        "DAY AND NIGHT" => r.day_night() == firered_native_prototype::daynight::DayNight::GameTime,
        "BATTLE SCENES" => r.battle_scenes() == 0,
        "BATTLE CAMERA" => r.battle_camera() == 0,
        // The dot and the CUSTOM comparison ask whether it is Modern's (FAST).
        "TEXT SPEED" => r.text_speed() == 2,
        _ => return None,
    })
}
/// The preset the rules are measured against: the one shown, and while CUSTOM is shown the nearer of the two (MODERN when
/// they are as near).
pub(super) fn reference(r: firered_native_prototype::core::Rules) -> firered_native_prototype::core::Rules {
    use firered_native_prototype::core::{Preset, Rules};
    match r.preset() {
        Preset::Modern => Rules::modern(),
        Preset::FireRed => Rules::firered(),
        Preset::Custom => {
            let apart = |p: Rules| all().filter(|row| rule_value(row.label, r) != rule_value(row.label, p)).count();
            if apart(Rules::firered()) < apart(Rules::modern()) { Rules::firered() } else { Rules::modern() }
        }
    }
}
/// Whether the row's value differs from the shown preset's (the dot on the row).
pub(super) fn differs(label: &str, r: firered_native_prototype::core::Rules) -> bool {
    // TEXT SPEED has four values: the dot compares the value itself.
    if label == "TEXT SPEED" {
        return r.text_speed() != reference(r).text_speed();
    }
    rule_value(label, r).is_some_and(|v| Some(v) != rule_value(label, reference(r)))
}

/// Every row in order, as one list (the settings cursor is an index into it).
pub(super) fn all() -> impl Iterator<Item = &'static Row> {
    GROUPS.iter().flat_map(|(_, rows)| rows.iter())
}
pub(super) fn count() -> usize {
    GROUPS.iter().map(|(_, r)| r.len()).sum()
}
/// A Story game is being played (#110's read, point 2): a row it does not obey is not shown. Set by `follow_play`.
static STORY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn set_story(story: bool) {
    STORY.store(story, std::sync::atomic::Ordering::Relaxed);
}

/// The row a Story game does not show (its scenes are always on).
const STORY_HIDES: &str = "MAP SCENES";

fn story() -> bool {
    STORY.load(std::sync::atomic::Ordering::Relaxed)
}

/// The three movement switches as the player set them (D-1053), set each frame OPTION runs (`controls`, `draw`).
static SWITCHES: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const SW_FREE: u8 = 1;
const SW_THIRD: u8 = 2;

fn set_switches(free_move: bool, third_person: bool) {
    SWITCHES.store(u8::from(free_move) * SW_FREE | u8::from(third_person) * SW_THIRD, std::sync::atomic::Ordering::Relaxed);
}

/// What the switches do to walking (`Walk`): whether the game walks freely (`free_walk_active`), and so which of the two rows change a step.
/// The answers come from the movement code's own functions (main.rs), never restated here.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Walk {
    pub free_move: bool,
    pub third_person: bool,
}

impl Walk {
    fn now() -> Walk {
        let v = SWITCHES.load(std::sync::atomic::Ordering::Relaxed);
        Walk { free_move: v & SW_FREE != 0, third_person: v & SW_THIRD != 0 }
    }
    fn free_active(self) -> bool {
        super::free_walk_active(self.free_move, self.third_person)
    }
}

/// Rows shown exactly when toggling them changes movement (owner D-1053): DIAGONAL STEPS and SMOOTH MOVEMENT, each by the movement code's predicate.
/// The saved values are kept while a row is not shown.
const DIAGONAL_ROW: &str = "DIAGONAL STEPS";
const SMOOTH_ROW: &str = "SMOOTH MOVEMENT";

/// Whether OPTION shows the row: every row but MAP SCENES in a Story game (`story`), which always has its scenes (Y-8), and not DIAGONAL STEPS
/// when toggling it would change nothing (`walk`).
pub(super) fn visible(row: &Row, story: bool, walk: Walk) -> bool {
    let changes_walk = match row.label {
        DIAGONAL_ROW => super::diagonal_steps_apply(walk.third_person, walk.free_active()),
        SMOOTH_ROW => super::smooth_movement_applies(walk.free_active()),
        _ => true,
    };
    !(story && row.label == STORY_HIDES) && changes_walk
}

pub(super) fn at(i: usize) -> &'static Row {
    all().nth(i % count()).expect("a row")
}
/// The group a row is in, and the group's first row.
pub(super) fn group_of(i: usize) -> (usize, usize) {
    let i = i % count();
    let mut first = 0;
    for (g, (_, rows)) in GROUPS.iter().enumerate() {
        if i < first + rows.len() {
            return (g, first);
        }
        first += rows.len();
    }
    (0, 0)
}
/// Up (-1) or down (+1) inside the row's group to the next row shown, wrapping; 0 keeps the row, or moves off a row
/// not shown.
pub(super) fn step(i: usize, d: i32) -> usize {
    step_in(i, d, story(), Walk::now())
}
fn step_in(i: usize, d: i32, story: bool, walk: Walk) -> usize {
    let (g, first) = group_of(i);
    let n = GROUPS[g].1.len() as i32;
    let mut k = (i - first) as i32;
    for _ in 0..n {
        k = (k + d).rem_euclid(n);
        if visible(&GROUPS[g].1[k as usize], story, walk) {
            break;
        }
        if d == 0 {
            k += 1;
        }
    }
    first + k.rem_euclid(n) as usize
}
/// The first row shown of the previous (-1) or next (+1) group, wrapping.
pub(super) fn change_group(i: usize, d: i32) -> usize {
    let (g, _) = group_of(i);
    let g = (g as i32 + d).rem_euclid(GROUPS.len() as i32) as usize;
    step(GROUPS[..g].iter().map(|(_, r)| r.len()).sum(), 0)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub group: usize,
    /// Name, value ("ON", "OFF" or empty for an action), highlighted.
    pub rows: Vec<(String, String, bool)>,
    pub help: String,
    pub prompts: Vec<(String, String)>,
    /// The group has rows below the ones shown (BL-3025: the "More below" mark).
    pub more_below: bool,
    /// The group has rows above the ones shown (BL-3202): the same one line says so, so no row moves when it appears.
    pub more_above: bool,
    /// Which shown rows differ from the shown preset (RULES, BL-3218); set when the screen is drawn.
    pub differs: Vec<bool>,
}

impl Shown {
    /// The one line under the rows that says which way rows are hidden, or nothing when the group fits.
    pub fn hidden_mark(&self) -> Option<&'static str> {
        match (self.more_above, self.more_below) {
            (true, true) => Some("More above and below"),
            (true, false) => Some("More above"),
            (false, true) => Some("More below"),
            (false, false) => None,
        }
    }
}

#[derive(Resource, Default)]
pub(super) struct OptionScreen {
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
}

/// What the screen shows for the cursor `i`.
pub(super) fn shown(i: usize, on: impl Fn(KeyCode) -> bool, special: impl Fn(&str) -> Option<String>, pad_ui: bool, pad: &Pad) -> Shown {
    shown_in(i, on, special, pad_ui, pad, story(), Walk::now())
}
fn shown_in(i: usize, on: impl Fn(KeyCode) -> bool, special: impl Fn(&str) -> Option<String>, pad_ui: bool, pad: &Pad, story: bool, walk: Walk) -> Shown {
    let i = step_in(i % count(), 0, story, walk);
    let (g, first) = group_of(i);
    // The group's rows the game shows (`visible`), the cursor counted among them.
    let rows: Vec<&Row> = GROUPS[g].1.iter().filter(|r| visible(r, story, walk)).collect();
    let cursor = rows.iter().position(|r| std::ptr::eq(*r, &GROUPS[g].1[i - first])).unwrap_or(0);
    // RULES keeps its first row (PRESET) on top and scrolls the rules under it; the other groups scroll all their rows.
    let (pinned, n) = if GROUPS[g].0 == RULES_GROUP { (1, RULES_SHOWN) } else { (0, ROWS_SHOWN) };
    let top = if cursor < pinned { 0 } else { (cursor - pinned).saturating_sub(n - 1).min((rows.len() - pinned).saturating_sub(n)) };
    let shown_rows = rows
        .iter()
        .enumerate()
        .filter(|(k, _)| *k < pinned || (*k >= pinned + top && *k < pinned + top + n))
        .map(|(k, r)| {
            let value = if ACTIONS.contains(&r.key) {
                String::new()
            } else if let Some(v) = special(r.label) {
                v
            } else if on(r.key) {
                "ON".into()
            } else {
                "OFF".into()
            };
            (r.label.to_string(), value, k == cursor)
        })
        .collect();
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let change = if ACTIONS.contains(&rows[cursor].key) { "GO" } else { "CHANGE" };
    let prompts = if pad_ui {
        vec![
            p(pad.name(Gb::South), change),
            p(&format!("{} / {}", pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger)), "GROUP"),
            p(pad.name(Gb::East), "BACK"),
        ]
    } else {
        vec![p("Left / Right", change), p("Q / E", "GROUP"), p("Esc / Tab", "BACK")]
    };
    let more_below = pinned + top + n < rows.len();
    Shown { group: g, rows: shown_rows, help: rows[cursor].help.to_string(), prompts, more_below, more_above: top > 0, ..Default::default() }
}

/// The keyboard on OPTION: up and down move the cursor the controller's D-pad moves, Q / E change the
/// group, left, right, Space or Enter change the highlighted row (the settings handler in `input` reads
/// the pick the same frame). Tab, Esc and the R reset stay with `input`.
pub(super) fn controls(p: Res<super::Preferences>, keys: Res<ButtonInput<KeyCode>>, mut pad: ResMut<Pad>) {
    set_switches(p.free_move, p.third_person);
    if !p.menu {
        return;
    }
    for key in keys.get_just_pressed() {
        press(&mut pad, *key);
    }
}

/// One key on OPTION, as `controls` reads it.
fn press(pad: &mut Pad, key: KeyCode) {
    match key {
        KeyCode::ArrowUp => pad.row = step(pad.row, -1),
        KeyCode::ArrowDown => pad.row = step(pad.row, 1),
        KeyCode::KeyQ => pad.row = change_group(pad.row, -1),
        KeyCode::KeyE => pad.row = change_group(pad.row, 1),
        // Left and Right change values: on an action row (no value) they do nothing.
        KeyCode::ArrowLeft | KeyCode::ArrowRight if is_action(pad.row) => {}
        KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::Space | KeyCode::Enter | KeyCode::NumpadEnter => {
            pad.option_dir = match key {
                KeyCode::ArrowLeft => -1,
                KeyCode::ArrowRight => 1,
                _ => 0,
            };
            pad.option_pick = Some(at(pad.row).key);
        }
        _ => {}
    }
}

/// The rows whose value is not ON or OFF, and the rules' rows (they live in the save, not config.ini).
pub(super) fn special_value(label: &str, battle_set: bool, game_speed: u8, overworld: bool, rules: firered_native_prototype::core::Rules) -> Option<String> {
    use firered_native_prototype::core::Preset;
    let on_off = |b: bool| if b { "ON" } else { "OFF" }.to_string();
    match label {
        "BATTLE STYLE" => Some(if battle_set { "SET" } else { "SHIFT" }.into()),
        "GAME SPEED" => Some(format!("{}x", game_speed.max(1))),
        "ENCOUNTER STYLE" => Some(if overworld { "OVERWORLD" } else { "RANDOM" }.into()),
        "PRESET" => Some(match rules.preset() {
            Preset::Modern => "MODERN",
            Preset::FireRed => "FIRERED ORIGINAL",
            Preset::Custom => "CUSTOM",
        }
        .into()),
        "BOXES FROM THE MENU" => Some(on_off(rules.boxes_from_menu)),
        "MOVE MEMORY" => Some(on_off(rules.remember_moves)),
        "MODERN BATTLES" => Some(on_off(rules.split)),
        "AUTOSAVE" => Some(on_off(rules.autosave())),
        "CATCH FORMULA" => Some(if rules.catch_formula() { "MODERN" } else { "FIRERED" }.into()),
        "EXP. SHARE" => Some(on_off(rules.exp_share())),
        "ABILITIES" => Some(if rules.abilities() { "MODERN" } else { "FIRERED" }.into()),
        "POISON IN THE FIELD" => Some(on_off(rules.poison_in_field())),
        "NICKNAME AFTER A CATCH" => Some(on_off(rules.nickname_after_catch())),
        "FREE PREMIER BALL" => Some(on_off(rules.premier_ball_bonus())),
        "TMS NOT USED UP" => Some(on_off(rules.tms_kept())),
        "NO BAG LIMIT" => Some(on_off(rules.bag_unlimited())),
        "REPEL: USE ANOTHER" => Some(on_off(rules.repel_again())),
        "REGIONAL FORMS" => Some(on_off(rules.regional_forms())),
        "MEGA EVOLUTION" => Some(on_off(rules.mega_evolution())),
        "EGG NATURE" => Some(on_off(rules.egg_nature())),
        "EGG IVS" => Some(on_off(rules.egg_ivs())),
        "EGG MOVES FROM THE MOTHER" => Some(on_off(rules.egg_mother_moves())),
        "EGG BALL" => Some(on_off(rules.egg_ball())),
        "EGG ABILITY" => Some(on_off(rules.egg_ability())),
        "EGG CYCLES" => Some(on_off(rules.egg_cycles())),
        "MASTER TRAINERS" => Some(on_off(rules.master_trainers())),
        "BADGE STAT BOOSTS" => Some(on_off(rules.badge_boost())),
        "WILD SIZE AND AURA" => Some(on_off(rules.wild_size())),
        "TRAINERS" => Some(if rules.smart_trainers() { "SMART" } else { "ORIGINAL" }.into()),
        "WILD POKEMON" => Some(if rules.sensible_wild() { "SENSIBLE" } else { "ORIGINAL" }.into()),
        "DAY AND NIGHT" => Some(rules.day_night().label().into()),
        "BATTLE SCENES" => Some(firered_native_prototype::big_moments::Scenes::from_index(rules.battle_scenes()).label().into()),
        "BATTLE CAMERA" => Some(if rules.battle_camera() == 0 { "DYNAMIC" } else { "STATIC" }.into()),
        "TEXT SPEED" => Some(firered_native_prototype::talk::speed_label(rules.text_speed()).into()),
        _ => None,
    }
}

/// A heading's line.
const HEADING_H: f32 = 22.;

/// The RULES page (BL-3218): PRESET pinned on top, the rules under their headings, the "More above / below" line.
fn rules_body(col: &mut ChildSpawnerCommands, kit: &Kit, shown: &Shown, accent: Accent) {
    let preset = shown.rows.first().cloned().unwrap_or_default();
    parts::list_row_marked(col, kit, Icon::Options, &preset.0, &preset.1, preset.2, accent, t::OPTION_ROW_W, false);
    col.spawn(Node { height: px(6.), flex_shrink: 0., ..default() });
    let mut section = None;
    for (k, (name, value, selected)) in shown.rows.iter().enumerate().skip(1) {
        if section_of(name) != section {
            section = section_of(name);
            if let Some(heading) = section {
                col.spawn(Node { height: px(HEADING_H), flex_shrink: 0., align_items: AlignItems::End, padding: UiRect::left(px(t::PAD_DISC)), ..default() })
                    .with_child(kit.text(t::TAB, heading, t::INK_SOFT));
            }
        }
        parts::list_row_marked(col, kit, Icon::Options, name, value, *selected, accent, t::OPTION_ROW_W, shown.differs.get(k).copied().unwrap_or(false));
    }
    if let Some(mark) = shown.hidden_mark() {
        col.spawn(kit.text(t::BODY_SMALL, mark, t::INK_SOFT));
    }
}

/// Draws the screen while the settings are open.
pub(super) fn draw(
    mut c: Commands,
    mut screen: ResMut<OptionScreen>,
    p: Res<super::Preferences>,
    pad: Res<Pad>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    session: Res<super::persistence::Session>,
) {
    let screen = &mut *screen;
    if !p.menu {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let rules = session.state.rules();
    let special = |label: &str| match label {
        "MUSIC VOLUME" => Some(p.music_volume.to_string()),
        "SOUND VOLUME" => Some(p.sound_volume.to_string()),
        _ => special_value(label, p.battle_set, p.game_speed, p.roaming, rules),
    };
    set_switches(p.free_move, p.third_person);
    let mut shown = shown(pad.row, |k| super::setting_on(&p, k), special, pad.shows_pad(), &pad);
    if at(pad.row).label == "GPU PREPROCESSING" {
        shown.help = help_for(at(pad.row), p.gpu_preprocessing != p.gpu_preprocessing_at_start);
    }
    shown.differs = shown.rows.iter().map(|(name, _, _)| differs(name, rules)).collect();
    let state = format!("{shown:?}");
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Slate;
    let labels: Vec<&str> = GROUPS.iter().map(|(name, _)| *name).collect();
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Options, "OPTION", |r| {
                let (l, rr) = if pad.shows_pad() { (pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger)) } else { ("Q", "E") };
                parts::tabs(r, &kit, accent, &labels, shown.group, l, rr);
            });
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                flex_direction: FlexDirection::Column,
                row_gap: px(t::GAP_DEX_ROWS),
                ..default()
            })
            .with_children(|col| {
                if GROUPS[shown.group].0 == RULES_GROUP {
                    rules_body(col, &kit, &shown, accent);
                    return;
                }
                for (name, value, selected) in &shown.rows {
                    parts::list_row(col, &kit, Icon::Options, name, value, *selected, accent, t::OPTION_ROW_W);
                }
                if let Some(mark) = shown.hidden_mark() {
                    col.spawn(kit.text(t::BODY_SMALL, mark, t::INK_SOFT));
                }
            });
            parts::help_line(root, &kit, &shown.help);
            let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            parts::prompt_bar(root, &kit, &pr);
            parts::version_mark(root, &kit);
        })
        .id();
    screen.root = Some(root);
    screen.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #110's read, point 2: a Story game does not show MAP SCENES, the one row it does not obey; the cursor steps
    /// over it and a group change never lands on it. In Free play it is shown.
    #[test]
    fn a_story_game_does_not_show_map_scenes() {
        let m = all().position(|r| r.label == STORY_HIDES).expect("MAP SCENES");
        let (g, first) = group_of(m);
        let labels = |story: bool| shown_in(first, |_| false, |_| None, false, &Pad::default(), story, Walk::default()).rows.into_iter().map(|r| r.0).collect::<Vec<_>>();
        assert!(labels(false).iter().any(|l| l == "MAP SCENES"));
        assert!(!labels(true).iter().any(|l| l == "MAP SCENES"), "{:?}", labels(true));
        let n = GROUPS[g].1.len();
        let mut i = first;
        for _ in 0..2 * n {
            i = step_in(i, 1, true, Walk::default());
            assert_ne!(i, m, "the cursor never stops on MAP SCENES in a Story game");
        }
        assert_ne!(step_in(m, 0, true, Walk::default()), m, "a cursor left on it moves off");
        assert_eq!(step_in(m, 0, false, Walk::default()), m);
    }

    /// D-1053: each of the two rows is shown exactly when the movement code's own predicate says toggling it changes movement, over every
    /// combination of MOVE FREELY, the third-person camera and the row's own switch; the cursor never stops on a row not shown.
    #[test]
    fn walk_rows_are_shown_exactly_when_they_change_movement() {
        let d = all().position(|r| r.label == DIAGONAL_ROW).expect("DIAGONAL STEPS");
        let sm = all().position(|r| r.label == SMOOTH_ROW).expect("SMOOTH MOVEMENT");
        let (g, first) = group_of(d);
        assert_eq!(g, group_of(sm).0);
        for free_move in [false, true] {
            for third_person in [false, true] {
                let walk = Walk { free_move, third_person };
                let free_active = free_move && third_person;
                let labels = shown_in(first, |_| false, |_| None, false, &Pad::default(), false, walk).rows.into_iter().map(|r| r.0).collect::<Vec<_>>();
                let has = |l: &str| labels.iter().any(|x| x == l);
                assert_eq!(has("DIAGONAL STEPS"), third_person && !free_active, "{walk:?}");
                assert_eq!(has("SMOOTH MOVEMENT"), !free_active, "{walk:?}");
                assert!(has("MOVE FREELY"), "{walk:?}: the other rows stay");
                let mut i = first;
                for _ in 0..2 * GROUPS[g].1.len() {
                    i = step_in(i, 1, false, walk);
                    assert!(i != d || has("DIAGONAL STEPS"), "{walk:?}: the cursor stops on DIAGONAL STEPS only when shown");
                    assert!(i != sm || has("SMOOTH MOVEMENT"), "{walk:?}: the cursor stops on SMOOTH MOVEMENT only when shown");
                }
            }
        }
    }

    /// D-185 (BL-3067): every group and row name is in capitals, as FireRed has them.
    #[test]
    fn group_and_row_names_are_in_capitals() {
        for (group, rows) in GROUPS {
            assert!(!group.chars().any(|c| c.is_ascii_lowercase()), "{group:?}");
            for r in rows {
                assert!(!r.label.chars().any(|c| c.is_ascii_lowercase()), "{:?}", r.label);
            }
        }
    }

    /// BL-3098 (D-255): GPU PREPROCESSING is a DISPLAY row with ON and OFF, its help line, and the line that a
    /// change waits for the next start once its value differs from the start's.
    #[test]
    fn gpu_preprocessing_is_a_display_row() {
        let (display, rows) = GROUPS[2];
        assert_eq!(display, "DISPLAY");
        let r = rows.iter().find(|r| r.label == "GPU PREPROCESSING").expect("the row");
        assert_eq!(r.key, KeyCode::F20);
        assert_eq!(r.help, "Turn it OFF if the game closes with an error as it starts.");
        let i = all().position(|x| x.key == KeyCode::F20).unwrap();
        let mine = |s: &Shown| s.rows.iter().find(|(n, _, _)| n == "GPU PREPROCESSING").cloned().unwrap();
        assert_eq!(mine(&shown(i, |k| k == KeyCode::F20, |_| None, false, &Pad::default())), ("GPU PREPROCESSING".into(), "ON".into(), true));
        assert_eq!(mine(&shown(i, |_| false, |_| None, false, &Pad::default())).1, "OFF");
        assert_eq!(help_for(r, false), r.help);
        assert_eq!(help_for(r, true), "This takes effect the next time you start the game.");
        assert!(!ACTIONS.contains(&KeyCode::F20));
    }

    /// Owner 12-10 (OPTION > HELP): Left or Right on I'M STUCK ran it. An action row runs only on A / Space / Enter and shows no value, on every page:
    /// Left and Right on every action row of every page pick nothing, on the keyboard and on the pad, and an action row's value is empty.
    #[test]
    fn left_and_right_do_nothing_on_an_action_row_and_it_shows_no_value() {
        let mut found = 0;
        for i in 0..count() {
            if !is_action(i) {
                continue;
            }
            found += 1;
            for arrow in [KeyCode::ArrowLeft, KeyCode::ArrowRight] {
                let mut pad = Pad::default();
                pad.row = i;
                press(&mut pad, arrow);
                assert_eq!((pad.option_pick, pad.option_dir), (None, 0), "{arrow:?} on {}", at(i).label);
            }
            let mut pad = Pad::default();
            pad.row = i;
            press(&mut pad, KeyCode::Enter);
            assert_eq!(pad.option_pick, Some(at(i).key), "Enter runs {}", at(i).label);
            let shown = shown(i, |_| true, |_| None, false, &Pad::default());
            assert_eq!(shown.rows.iter().find(|r| r.0 == at(i).label).map(|r| r.1.as_str()), Some(""), "{} shows no value", at(i).label);
        }
        assert_eq!(found, ACTIONS.len(), "every action key is a row");
    }

    /// DENSE PARTICLES is not on the menu until it draws in a battle: no row names it, and the key it had is on no row.
    #[test]
    fn dense_particles_is_not_on_the_menu_until_it_draws() {
        assert!(all().all(|x| x.label != "DENSE PARTICLES" && x.key != KeyCode::F34));
    }

    /// The new row name and both of its help lines are no wider than texts the screen already shows (the
    /// longest row name and help line before BL-3098), measured with the embedded fonts' own advances.
    #[test]
    fn gpu_preprocessing_texts_fit_where_others_already_fit() {
        let width = |font: &[u8], text: &str| {
            let face = ttf_parser::Face::parse(font, 0).unwrap();
            text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).unwrap_or(0) as u32).sum::<u32>()
        };
        let (bold, medium) = (super::super::ui_tokens::POPPINS_BOLD, super::super::ui_tokens::POPPINS_MEDIUM);
        let others = || all().filter(|r| r.key != KeyCode::F20);
        let widest_name = others().map(|r| width(bold, r.label)).max().unwrap();
        let widest_help = others().map(|r| width(medium, r.help)).max().unwrap();
        let r = all().find(|r| r.key == KeyCode::F20).unwrap();
        assert!(width(bold, r.label) <= widest_name);
        assert!(width(medium, r.help) <= widest_help);
        assert!(width(medium, TAKES_EFFECT) <= widest_help);
    }

    /// BL-3218: every rule is under exactly one heading, in the order the rows are in; the dot marks the rows that differ
    /// from the shown preset, none under either preset and, under CUSTOM, only against the nearer preset.
    #[test]
    fn rules_are_sorted_and_marked_against_the_shown_preset() {
        use firered_native_prototype::core::Rules;
        let rules: Vec<&str> = GROUPS[1].1.iter().skip(1).map(|r| r.label).collect();
        let sorted: Vec<&str> = SECTIONS.iter().flat_map(|(_, rows)| rows.iter().copied()).collect();
        assert_eq!(rules, sorted, "each rule under one heading, rows in the headings' order");
        // The dot's own list of rules (`rule_value`) knows every rule row of the page: a row added to RULES and missing there
        // would silently get no dot.
        for row in GROUPS[1].1.iter().skip(1) {
            for rules in [Rules::modern(), Rules::firered()] {
                assert!(rule_value(row.label, rules).is_some(), "{} has no value for the dot", row.label);
            }
        }
        for rules in [Rules::modern(), Rules::firered()] {
            assert!(!all().any(|r| differs(r.label, rules)), "nothing marked while a preset is shown");
        }
        // One rule moved off Modern: only it is marked; the preset row shows CUSTOM through the real page's values.
        let one = Rules { remember_moves: false, ..Rules::modern() };
        let marked: Vec<&str> = all().filter(|r| differs(r.label, one)).map(|r| r.label).collect();
        assert_eq!(marked, ["MOVE MEMORY"]);
        assert_eq!(special_value("PRESET", false, 1, true, one).as_deref(), Some("CUSTOM"));
        // Most rules FireRed's: measured against FIRERED ORIGINAL.
        let near = Rules { autosave: Some(true), ..Rules::firered() };
        assert_eq!(all().filter(|r| differs(r.label, near)).map(|r| r.label).collect::<Vec<_>>(), ["AUTOSAVE"]);
        // Moving onto a preset by the row, and back, leaves the page showing that preset's name and no dot.
        assert_eq!(special_value("PRESET", false, 1, true, one.step_preset(-1)).as_deref(), Some("FIRERED ORIGINAL"));
        assert_eq!(special_value("PRESET", false, 1, true, one.step_preset(0)).as_deref(), Some("MODERN"));
    }

    /// option-keys.json is the one table of the keys: every row is in it with its key, nothing else is, and no key stands twice.
    #[test]
    fn the_key_table_is_the_rows_and_no_key_stands_twice() {
        let table: serde_json::Value = serde_json::from_str(include_str!("../option-keys.json")).unwrap();
        let (rows, reserved) = (table["rows"].as_object().unwrap(), table["reserved"].as_object().unwrap());
        assert_eq!(rows.len(), all().count());
        for r in all() {
            let key = format!("{:?}", r.key);
            assert_eq!(rows.get(r.label).and_then(|k| k.as_str()), Some(key.as_str()), "{}", r.label);
        }
        let mut keys: Vec<&str> = rows.values().chain(reserved.values()).filter_map(|k| k.as_str()).collect();
        let all_keys = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), all_keys, "a key stands twice");
    }

    #[test]
    fn every_row_once_and_the_cursor_stays_in_its_group() {
        let keys: Vec<KeyCode> = all().map(|r| r.key).collect();
        let mut unique = keys.clone();
        unique.sort_by_key(|k| format!("{k:?}"));
        unique.dedup();
        assert_eq!(unique.len(), keys.len(), "a key on two rows");
        // Up from a group's first row wraps to its last; down from its last to its first.
        let (_, first) = group_of(3);
        assert_eq!(first, 3);
        // BATTLE STYLE shows SHIFT or SET, not ON or OFF.
        let s = shown(0, |_| false, |l| special_value(l, false, 2, true, firered_native_prototype::core::Rules::modern()), false, &Pad::default());
        assert_eq!(s.rows[0], ("BATTLE STYLE".to_string(), "SHIFT".to_string(), true));
        // GAME SPEED shows the speed (D-24, BL-3025 point 10).
        assert_eq!(s.rows[2], ("GAME SPEED".to_string(), "2x".to_string(), false));
        // ENCOUNTER STYLE is the one row about wild Pokemon (no WILD ENCOUNTERS switch): OVERWORLD or RANDOM.
        assert_eq!(s.rows[1], ("ENCOUNTER STYLE".to_string(), "OVERWORLD".to_string(), false));
        assert!(!s.rows.iter().any(|r| r.0 == "WILD ENCOUNTERS"));
        assert_eq!(special_value("ENCOUNTER STYLE", false, 1, false, firered_native_prototype::core::Rules::modern()).as_deref(), Some("RANDOM"));
        // RULES (rows 3 to 33, TEXT SPEED the last: BL-3218, NICKNAME AFTER A CATCH CT-3, REGIONAL FORMS FV-2, MEGA EVOLUTION MG-1, DAY AND NIGHT TD-1, MASTER TRAINERS MT-1, BADGE STAT BOOSTS, BATTLE SCENES (MO-26), the BAG rows (TMS NOT USED UP, NO BAG LIMIT, REPEL: USE ANOTHER), the six egg rows BR-6, AUTOSAVE row 16): up from its first row wraps
        // to its last; PRESET shows the preset's name.
        assert_eq!(step(3, -1), 33);
        assert_eq!(step(33, 1), 3);
        assert_eq!(GROUPS[1].1.last().map(|r| r.label), Some("TEXT SPEED"));
        assert_eq!(at(26).label, "AUTOSAVE");
        let find = |s: &Shown, l: &str| s.rows.iter().find(|r| r.0 == l).cloned().unwrap_or_default();
        // ABILITIES shows MODERN or FIRERED, not ON or OFF (AB-1).
        let modern = |at: usize| shown(at, |_| false, |l| special_value(l, false, 1, true, firered_native_prototype::core::Rules::modern()), false, &Pad::default());
        assert_eq!(find(&modern(7), "ABILITIES"), ("ABILITIES".to_string(), "MODERN".to_string(), false));
        // MEGA EVOLUTION (MG-1) shows ON in Modern and OFF in FireRed original, under ABILITIES.
        assert_eq!(find(&modern(7), "MEGA EVOLUTION"), ("MEGA EVOLUTION".to_string(), "ON".to_string(), true));
        assert_eq!(GROUPS[1].1[GROUPS[1].1.iter().position(|r| r.label == "ABILITIES").unwrap() + 1].label, "MEGA EVOLUTION");
        // A row's place by its label (rows are added: BATTLE SCENES came in the BATTLES section).
        let at = |label: &str| all().position(|r| r.label == label).expect(label);
        // POISON IN THE FIELD shows ON or OFF: OFF in Modern, ON in FireRed original (BL-3217).
        assert_eq!(find(&modern(at("POISON IN THE FIELD")), "POISON IN THE FIELD"), ("POISON IN THE FIELD".to_string(), "OFF".to_string(), true));
        // WILD SIZE AND AURA (SZ-6) shows ON in Modern and OFF in FireRed original, under POISON IN THE FIELD.
        assert_eq!(find(&modern(at("WILD SIZE AND AURA")), "WILD SIZE AND AURA"), ("WILD SIZE AND AURA".to_string(), "ON".to_string(), true));
        assert_eq!(special_value("WILD SIZE AND AURA", false, 1, true, firered_native_prototype::core::Rules::firered()).as_deref(), Some("OFF"));
        assert_eq!(GROUPS[1].1[GROUPS[1].1.iter().position(|r| r.label == "POISON IN THE FIELD").unwrap() + 1].label, "WILD SIZE AND AURA");
        let pfirst = shown(3, |_| false, |l| special_value(l, false, 1, true, firered_native_prototype::core::Rules::firered()), false, &Pad::default());
        assert_eq!(pfirst.rows[0], ("PRESET".to_string(), "FIRERED ORIGINAL".to_string(), true));
        assert_eq!(pfirst.rows[1].1, "OFF");
        let plast = shown(at("AUTOSAVE"), |_| false, |l| special_value(l, false, 1, true, firered_native_prototype::core::Rules::firered()), false, &Pad::default());
        let catching = shown(at("CATCH FORMULA"), |_| false, |l| special_value(l, false, 1, true, firered_native_prototype::core::Rules::firered()), false, &Pad::default());
        assert_eq!(find(&catching, "CATCH FORMULA"), ("CATCH FORMULA".to_string(), "FIRERED".to_string(), true));
        assert_eq!(find(&shown(7, |_| false, |l| special_value(l, false, 1, true, firered_native_prototype::core::Rules::firered()), false, &Pad::default()), "MEGA EVOLUTION"), ("MEGA EVOLUTION".to_string(), "OFF".to_string(), true));
        assert_eq!(find(&plast, "AUTOSAVE"), ("AUTOSAVE".to_string(), "OFF".to_string(), true));
        // PRESET stays on top while the rules scroll under it.
        assert_eq!(plast.rows[0].0, "PRESET");
        assert_eq!(plast.rows.len(), 1 + RULES_SHOWN);
        // RB from GAME is RULES' first row; LB from GAME wraps to ADVANCED.
        assert_eq!(change_group(1, 1), 3);
        assert_eq!(group_of(change_group(0, -1)).0, GROUPS.len() - 1);
        // The ADVANCED group scrolls and keeps the cursor on screen.
        let last = count() - 1;
        let s = shown(last, |_| true, |_| None, false, &Pad::default());
        assert_eq!(s.rows.len(), ROWS_SHOWN);
        assert!(s.rows.last().unwrap().2);
        // "More below" while rows are hidden below, not at the group's end or in a group that fits.
        assert!(!s.more_below);
        let advanced = GROUPS[GROUPS.len() - 1].1.len();
        assert_eq!(shown(change_group(last, 0), |_| true, |_| None, false, &Pad::default()).more_below, advanced > ROWS_SHOWN);
        assert!(!shown(0, |_| true, |_| None, false, &Pad::default()).more_below);
        // Rows hidden above are marked too (BL-3202), by the same one line: on a group's last row when it scrolls, in
        // the middle both ways, never in a group that fits or on a scrolling group's first rows.
        assert_eq!(s.more_above, advanced > ROWS_SHOWN);
        assert_eq!(s.hidden_mark(), (advanced > ROWS_SHOWN).then_some("More above"));
        let first = shown(change_group(last, 0), |_| true, |_| None, false, &Pad::default());
        assert!(!first.more_above);
        assert_eq!(first.hidden_mark(), (advanced > ROWS_SHOWN).then_some("More below"));
        assert_eq!(shown(0, |_| true, |_| None, false, &Pad::default()).hidden_mark(), None);
        // DAY AND NIGHT (TD-1) shows its three values by name: GAME TIME in Modern, ALWAYS DAY in FireRed original, PC CLOCK between.
        assert_eq!(find(&modern(at("DAY AND NIGHT")), "DAY AND NIGHT").1, "GAME TIME");
        assert_eq!(special_value("DAY AND NIGHT", false, 1, true, firered_native_prototype::core::Rules::firered()).as_deref(), Some("ALWAYS DAY"));
        let pc = firered_native_prototype::core::Rules { day_night: Some(firered_native_prototype::daynight::DayNight::PcClock), ..firered_native_prototype::core::Rules::modern() };
        assert_eq!(special_value("DAY AND NIGHT", false, 1, true, pc).as_deref(), Some("PC CLOCK"));
        assert_eq!(special_value("PRESET", false, 1, true, pc).as_deref(), Some("CUSTOM"), "one change from a preset shows CUSTOM");
        assert!(differs("DAY AND NIGHT", pc) && all().filter(|r| differs(r.label, pc)).count() == 1, "and only its row is marked");
        // RULES has 25 rules where 5 are shown under PRESET: its last row hides the first twenty, its first row the last twenty.
        assert_eq!(find(&modern(at("REGIONAL FORMS")), "REGIONAL FORMS"), ("REGIONAL FORMS".to_string(), "ON".to_string(), true));
        assert_eq!(special_value("REGIONAL FORMS", false, 1, true, firered_native_prototype::core::Rules::firered()).as_deref(), Some("OFF"));
        // AUTOSAVE has the egg rows below it; the last row (TEXT SPEED, after EGG CYCLES) has none and shows the last five rules, the egg rows' values ON in Modern and OFF in FireRed original.
        assert!(plast.more_above && plast.more_below && plast.hidden_mark() == Some("More above and below"));
        let end = shown(at("TEXT SPEED"), |_| false, |l| special_value(l, false, 1, true, firered_native_prototype::core::Rules::firered()), false, &Pad::default());
        assert!(end.more_above && !end.more_below && end.hidden_mark() == Some("More above"));
        assert_eq!(find(&end, "EGG CYCLES"), ("EGG CYCLES".to_string(), "OFF".to_string(), false));
        assert_eq!(find(&end, "TEXT SPEED"), ("TEXT SPEED".to_string(), "MID".to_string(), true));
        assert_eq!(find(&modern(at("EGG CYCLES")), "EGG IVS"), ("EGG IVS".to_string(), "ON".to_string(), false));
        assert_eq!(end.rows.iter().skip(1).map(|r| r.0.as_str()).collect::<Vec<_>>(), ["EGG MOVES FROM THE MOTHER", "EGG BALL", "EGG ABILITY", "EGG CYCLES", "TEXT SPEED"]);
        assert!(!pfirst.more_above && pfirst.more_below);
        let both = Shown { more_above: true, more_below: true, ..Default::default() };
        assert_eq!(both.hidden_mark(), Some("More above and below"));
    }
}
