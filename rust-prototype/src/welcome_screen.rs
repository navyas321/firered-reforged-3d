//! Oak's welcome on screen (0.10.0 S-3, Y-4 to Y-7): a NEW GAME of the story opens it before the bedroom. It draws
//! `welcome::Welcome` (the steps as FireRed runs them) and gives it the keys; when it is done, the save takes the two
//! names and the field starts.
//!
//! The screen: one controls page in FireRed's own words (gControlsGuide_Text_*), its keys named for the device in use
//! (Y-4); then the text box with each line, the answers of a question beside it (BOY / GIRL, YES / NO, the rival's
//! menu), and the name entry (the nickname screen's, Y-6) under FireRed's title. The keys: Space / Enter or A is A;
//! Esc / Shift / Backspace or B is B; the arrows or the D-pad move; on the name entry, those of the nickname screen.
use super::gamepad::Pad;
use super::name_entry::Entry;
use super::models::Catalog;
use super::persistence::Session;
use super::portraits::{self, Portraits};
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::welcome::{Figure, Key, Welcome};
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use firered_native_prototype::intro::Intro;

/// NIDORAN F, the Pokémon Oak shows (CreateNidoranFSprite), by its model key.
const NIDORAN_F: &str = "nidoran_f";

/// The rows of the controls page: FireRed's button and its text (the SELECT and L / R pages are left out: neither
/// has its FireRed job in this game).
const CONTROLS: [(Button, &str); 4] = [
    (Button::Move, "gControlsGuide_Text_DPad"),
    (Button::A, "gControlsGuide_Text_AButton"),
    (Button::B, "gControlsGuide_Text_BButton"),
    (Button::Start, "gControlsGuide_Text_StartButton"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Button {
    Move,
    A,
    B,
    Start,
}

impl Button {
    /// The button's name on the device in use (Y-4).
    fn name(self, pad: &Pad) -> String {
        use bevy::input::gamepad::GamepadButton as Gb;
        match (self, pad.shows_pad()) {
            (Button::Move, true) => format!("{} / Left stick", pad.name(Gb::DPadUp)),
            (Button::A, true) => pad.name(Gb::South).into(),
            (Button::B, true) => pad.name(Gb::East).into(),
            (Button::Start, true) => pad.name(Gb::Start).into(),
            (Button::Move, false) => "Arrows / WASD".into(),
            (Button::A, false) => super::prompt_keys::OK.into(),
            (Button::B, false) => super::prompt_keys::BACK.into(),
            (Button::Start, false) => "Enter".into(),
        }
    }
}

#[derive(Resource)]
pub(super) struct WelcomeScreen {
    /// FireRed's texts and names, loaded at start-up (data/intro.json).
    intro: Intro,
    /// The welcome while it runs.
    pub welcome: Option<Welcome>,
    /// The frame it opened or closed on: the key that did it reaches neither it nor the field.
    just_changed: bool,
    root: Option<Entity>,
    drawn: Option<String>,
}

#[derive(Component, Clone, Copy)]
pub(super) struct Answer(usize);

impl WelcomeScreen {
    pub fn new(intro: Intro) -> Self {
        Self { intro, welcome: None, just_changed: false, root: None, drawn: None }
    }
    /// Opens the welcome: the new game's player model count (Y-7) and FireRed's Random() for an empty player name.
    pub fn open(&mut self, two_models: bool, draw: u16) {
        self.welcome = Some(Welcome::new(self.intro.clone(), two_models, draw));
        self.just_changed = true;
    }
    /// Where a Story game begins (FireRed's new_game.c, by the import).
    pub fn start(&self, world: &firered_native_prototype::World) -> Option<(String, firered_native_prototype::Cell)> {
        self.intro.start_in(world)
    }
    /// The field stands still while the welcome is up, and on the frame it closes.
    pub fn blocks_field(&self) -> bool {
        self.welcome.is_some() || self.just_changed
    }
    /// The models the welcome's stage shows, drawn as portraits while it is up (S-3): OAK and the rival (FireRed's
    /// PROF_OAK and BLUE pictures, by the people table) and NIDORAN F; the player is RED's picture, drawn with every
    /// set. Nothing when it is closed.
    pub fn stage_keys(&self, catalog: Option<&Catalog>) -> Vec<String> {
        if self.welcome.is_none() {
            return vec![];
        }
        let key = |graphics: &str| firered_native_prototype::people_models::model_key_in(graphics, |k| catalog.is_some_and(|c| c.has(k)));
        [key("OBJ_EVENT_GFX_PROF_OAK"), key("OBJ_EVENT_GFX_BLUE")].into_iter().flatten().map(str::to_string).chain([NIDORAN_F.to_string()]).collect()
    }
    /// The model key of who stands on the stage (Welcome::figure).
    fn figure_key(figure: Figure, catalog: Option<&Catalog>) -> Option<&'static str> {
        let key = |graphics: &str| firered_native_prototype::people_models::model_key_in(graphics, |k| catalog.is_some_and(|c| c.has(k)));
        match figure {
            Figure::Oak => key("OBJ_EVENT_GFX_PROF_OAK"),
            Figure::Rival => key("OBJ_EVENT_GFX_BLUE"),
            Figure::Player => key("OBJ_EVENT_GFX_RED_NORMAL"),
        }
    }
    /// The controller reads as on the launcher, Y changing the name entry's page.
    pub fn open_now(&self) -> bool {
        self.welcome.is_some()
    }
}

/// The key a smoke presses next on the welcome (the launcher and story smokes): A through the pages; on the name entry
/// A types the highlighted letter, then Enter finishes; on the rival's menu Down twice to GARY, then A.
pub(super) fn smoke_key(w: &Welcome) -> KeyCode {
    let rival_menu = matches!(w.asking(), Some(super::welcome::Ask::RivalMenu(_)));
    match &w.entry {
        Some(e) if e.text.is_empty() => KeyCode::Space,
        Some(_) => KeyCode::Enter,
        None if rival_menu && w.cursor < 2 => KeyCode::ArrowDown,
        None => KeyCode::Space,
    }
}

fn key(k: KeyCode) -> Option<Key> {
    match k {
        KeyCode::Space | KeyCode::Enter => Some(Key::A),
        KeyCode::Escape | KeyCode::Backspace | KeyCode::ShiftLeft => Some(Key::B),
        KeyCode::ArrowUp | KeyCode::KeyW => Some(Key::Up),
        KeyCode::ArrowDown | KeyCode::KeyS => Some(Key::Down),
        _ => None,
    }
}

/// PreUpdate, after the controller's keys: the welcome's presses; when it is done, the save takes the names.
pub(super) fn controls(
    mut screen: ResMut<WelcomeScreen>,
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    answers: Query<(&Interaction, &Answer), Changed<Interaction>>,
    mut session: ResMut<Session>,
) {
    let typed: Vec<KeyboardInput> = typed.read().cloned().collect();
    let screen = &mut *screen;
    if std::mem::take(&mut screen.just_changed) {
        return;
    }
    let Some(welcome) = screen.welcome.as_mut() else { return };
    let mut presses: Vec<Key> = if welcome.entry.is_some() {
        super::team_screen::name_presses(&keys, &typed).into_iter().map(Key::Name).collect()
    } else {
        keys.get_just_pressed().filter_map(|k| key(*k)).collect()
    };
    let clicked = answers.iter().find_map(|(i, a)| (*i == Interaction::Pressed).then_some(a.0));
    if let Some(i) = clicked {
        presses.clear();
        if let Err(e) = welcome.choose(i) {
            error!("welcome: {e}");
        }
    }
    for press in presses {
        if let Err(e) = welcome.press(press) {
            // A text the import lacks: logged; the welcome goes on as FireRed's would without it.
            error!("welcome: {e}");
        }
    }
    if welcome.done() {
        session.state.player_name = Some(welcome.player.clone());
        session.state.rival_name = Some(welcome.rival.clone());
        screen.welcome = None;
        screen.just_changed = true;
    }
}

/// Draws the welcome while it is up.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut screen: ResMut<WelcomeScreen>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<Pad>,
    pictures: Res<Portraits>,
    catalog: Option<Res<Catalog>>,
    server: Res<AssetServer>,
) {
    let s = &mut *screen;
    let Some(w) = &s.welcome else {
        if let Some(root) = s.root.take() {
            c.entity(root).despawn();
        }
        s.drawn = None;
        return;
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let pad_ui = pad.shows_pad();
    // The stage: who FireRed shows (OAK, the player, the rival) once that model is drawn (no stand-in picture of a
    // person), and NIDORAN F while it is out (its model's picture, else its other picture).
    let oak = w.figure().and_then(|f| WelcomeScreen::figure_key(f, catalog.as_deref())).and_then(|k| pictures.extra(k));
    let nidoran = w.nidoran_shown().then(|| pictures.extra(NIDORAN_F).unwrap_or_else(|| portraits::fallback(&server, NIDORAN_F)));
    let state = format!("{} {:?} {:?} {} {:?} {pad_ui} {:?} {} {}", w.on_controls(), w.line, w.answers(), w.cursor, w.entry, w.figure(), oak.is_some(), nidoran.is_some());
    if s.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = s.root.take() {
        c.entity(root).despawn();
    }
    s.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    use bevy::input::gamepad::GamepadButton as Gb;
    let (ok, back) = if pad_ui { (pad.name(Gb::South), pad.name(Gb::East)) } else { (super::prompt_keys::OK, super::prompt_keys::BACK) };
    let prompts: Vec<(&str, &str)> = match &w.entry {
        Some(_) if pad_ui => vec![(pad.name(Gb::South), "CHOOSE"), (pad.name(Gb::East), "DELETE"), (pad.name(Gb::North), "PAGE"), (pad.name(Gb::Start), "OK")],
        Some(_) => vec![("Type", "NAME"), ("Backspace", "DELETE"), ("PgDn", "PAGE"), ("Enter", "OK")],
        None => vec![(ok, "OK"), (back, "BACK")],
    };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
            BackgroundColor(t::INK),
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            if w.on_controls() {
                controls_page(root, &kit, w.intro(), &pad);
            } else if let Some(entry) = &w.entry {
                name_entry(root, &kit, w.entry_title().unwrap_or_default(), entry);
            } else {
                if oak.is_some() || nidoran.is_some() {
                    // The figure in the middle, NIDORAN F beside Oak (FireRed: Oak centred, NIDORAN F to his left).
                    root.spawn(Node {
                        position_type: PositionType::Absolute,
                        width: percent(100.),
                        top: px(t::COLUMN_TOP),
                        justify_content: JustifyContent::Center,
                        column_gap: px(t::PANEL_PAD),
                        ..default()
                    })
                    .with_children(|stage| {
                        if nidoran.is_some() {
                            parts::big_disc(stage, &kit, nidoran.clone());
                        }
                        if oak.is_some() {
                            parts::big_disc(stage, &kit, oak.clone());
                        }
                    });
                }
                root.spawn(Node { position_type: PositionType::Absolute, left: percent(4.), right: percent(4.), bottom: px(t::TEXT_BOX_BOTTOM), ..default() })
                    .with_children(|b| parts::text_box(b, &kit, None, &w.line, t::EVOLUTION_BOX_W));
                let answers = w.answers();
                if !answers.is_empty() {
                    // FireRed's answer box stands at the right, above the text box.
                    root.spawn(Node {
                        position_type: PositionType::Absolute,
                        right: percent(4.),
                        bottom: px(t::TEXT_BOX_BOTTOM + t::TEXT_BOX_H + t::GAP_BUTTONS),
                        width: px(t::BOX_ACTIONS_W),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(t::GAP_PANEL_BUTTONS),
                        ..default()
                    })
                    .with_children(|col| {
                        for (i, a) in answers.iter().enumerate() {
                            parts::panel_button_with(col, &kit, a, i == w.cursor, Accent::Flame, (bevy::ui::widget::Button, Answer(i)));
                        }
                    });
                }
            }
            parts::prompt_bar(root, &kit, &prompts);
        })
        .id();
    s.root = Some(root);
}

/// Y-4's one controls page: FireRed's words for each button, the button named for the device in use.
fn controls_page(root: &mut ChildSpawnerCommands, kit: &Kit, intro: &Intro, pad: &Pad) {
    let words = |label: &str| intro.pages(label, "", "").map(|p| p.join(" ").replace('\n', " ")).unwrap_or_default();
    root.spawn(Node { width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
        .with_children(|centre| {
            parts::panel(centre, Node { width: px(t::EVOLUTION_BOX_W * 0.7), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |p| {
                p.spawn(kit.text(t::BODY, words("gControlsGuide_Text_Intro"), t::INK));
                for (button, label) in CONTROLS {
                    p.spawn(Node { column_gap: px(t::PANEL_PAD), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                        row.spawn((Node { width: px(t::BOX_ACTIONS_W), flex_shrink: 0., ..default() },)).with_child(kit.text(t::TAB, button.name(pad), t::INK));
                        row.spawn(kit.text(t::BODY, words(label), t::INK));
                    });
                }
            });
        });
}

/// The name entry under FireRed's title (YOUR NAME?, RIVAL's NAME?).
fn name_entry(root: &mut ChildSpawnerCommands, kit: &Kit, title: &str, entry: &Entry) {
    root.spawn(Node { width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
        .with_children(|centre| {
            parts::panel(centre, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), align_items: AlignItems::Center, ..default() }, |p| {
                p.spawn(kit.text(t::TITLE, title, t::INK));
                parts::text_entry(p, kit, entry, Accent::Flame, None);
            });
        });
}
