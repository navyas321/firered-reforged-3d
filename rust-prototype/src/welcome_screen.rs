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
use super::stage_scale::{self, Figure as Fig, Kind, Pic};
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit, Portrait};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::welcome::{Figure, Key, Welcome};
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use firered_native_prototype::intro::Intro;

/// NIDORAN F, the Pokémon Oak shows (CreateNidoranFSprite), by its model key.
const NIDORAN_F: &str = "nidoran_f";
/// The longest the controls page holds A while the figures' pictures are drawn (s): a model that never draws does not
/// keep the welcome shut.
const FIGURES_WAIT_MAX: f32 = 3.0;
/// Every figure the welcome's stage shows, by FireRed's graphics: OAK, the rival, the player.
const FIGURES: [&str; 3] = ["OBJ_EVENT_GFX_PROF_OAK", "OBJ_EVENT_GFX_BLUE", "OBJ_EVENT_GFX_RED_NORMAL"];

/// Whether every figure the stage will show has its picture: each of `keys` whose model is installed is drawn. A
/// figure with no model installed is not waited for (the stage shows it as the design says for no model, at once).
fn figures_drawn<'a>(keys: impl IntoIterator<Item = &'a str>, installed: impl Fn(&str) -> bool, drawn: impl Fn(&str) -> bool) -> bool {
    keys.into_iter().filter(|k| installed(k)).all(drawn)
}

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
    /// Every figure's picture is drawn (or none is installed, or the wait is over): until then the controls page holds A,
    /// so no page with a figure shows before its picture. How long it has held, in seconds.
    ready: bool,
    waited: f32,
    /// Every figure the page shows is drawn on the stage (a figure whose model is not installed shows its stand-in
    /// or nothing at once): the hidden pictures wait for it.
    stage_ready: bool,
}

#[derive(Component, Clone, Copy)]
pub(super) struct Answer(usize);

impl WelcomeScreen {
    pub fn new(intro: Intro) -> Self {
        Self { intro, welcome: None, just_changed: false, root: None, drawn: None, ready: false, waited: 0., stage_ready: false }
    }
    /// Opens the welcome: the new game's player model count (Y-7) and FireRed's Random() for an empty player name.
    pub fn open(&mut self, two_models: bool, draw: u16) {
        self.welcome = Some(Welcome::new(self.intro.clone(), two_models, draw));
        self.just_changed = true;
        self.ready = false;
        self.waited = 0.;
    }
    /// The page's figures are all on the stage (for the hidden pictures: never before the figures are drawn).
    pub fn stage_ready(&self) -> bool {
        self.stage_ready
    }
    /// FireRed's intro import, which also says where every new game begins (Game::new_game).
    pub fn intro(&self) -> &Intro {
        &self.intro
    }
    /// The field stands still while the welcome is up, and on the frame it closes.
    pub fn blocks_field(&self) -> bool {
        self.welcome.is_some() || self.just_changed
    }
    /// The models the welcome's stage shows, drawn as portraits (S-3): OAK and the rival (FireRed's PROF_OAK and BLUE
    /// pictures, by the people table) and NIDORAN F; the player is RED's picture, drawn with every set. They are asked
    /// for from the first screen on (`first_screen`: the launcher is up), not at NEW GAME, so they are usually drawn
    /// before anyone reaches them. Nothing when neither is up.
    pub fn stage_keys(&self, catalog: Option<&Catalog>, first_screen: bool) -> Vec<String> {
        if self.welcome.is_none() && !first_screen {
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
    // The controls page holds A until every figure's picture is drawn: a page with a figure never shows without it.
    if welcome.on_controls() && !screen.ready {
        return;
    }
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
    time: Res<Time>,
    (window, ui_scale): (Single<&Window, With<PrimaryWindow>>, Res<UiScale>),
) {
    let s = &mut *screen;
    let Some(w) = &s.welcome else {
        if let Some(root) = s.root.take() {
            c.entity(root).despawn();
        }
        s.drawn = None;
        return;
    };
    // Ready once every figure with an installed model has its picture (none installed: at once), or after the most
    // the controls page waits.
    let installed = |k: &str| catalog.as_deref().is_some_and(|c| c.has(k));
    let keys: Vec<&str> = FIGURES.iter().filter_map(|g| firered_native_prototype::people_models::model_key_in(g, installed)).chain([NIDORAN_F]).collect();
    if !s.ready {
        s.waited += time.delta_secs();
        s.ready = figures_drawn(keys.iter().copied(), installed, |k| pictures.extra(k).is_some()) || s.waited >= FIGURES_WAIT_MAX;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let pad_ui = pad.shows_pad();
    // The stage: who FireRed shows (OAK, the player, the rival) once that model is drawn (no stand-in picture of a
    // person), and NIDORAN F while it is out: its model's picture; its other picture (the ROM's, else its letter) only
    // when no model of it is installed, so a model on its way never shows as a letter.
    let oak = w.figure().and_then(|f| WelcomeScreen::figure_key(f, catalog.as_deref())).and_then(|k| pictures.extra(k));
    let nidoran = w.nidoran_shown().then(|| pictures.extra(NIDORAN_F)).flatten().or_else(|| (w.nidoran_shown() && !installed(NIDORAN_F)).then(|| portraits::fallback(&server, NIDORAN_F)));
    // The page's figures are all there: the person's picture (or no model of him installed), NIDORAN F's (or its
    // stand-in) while it is out.
    s.stage_ready = s.ready
        && w.figure().is_none_or(|f| WelcomeScreen::figure_key(f, catalog.as_deref()).is_none_or(|k| !installed(k) || pictures.stage_pic(k).is_some()))
        && (!w.nidoran_shown() || !installed(NIDORAN_F) || pictures.stage_pic(NIDORAN_F).is_some());
    let view = (window.width() / ui_scale.0, window.height() / ui_scale.0);
    let state = format!("{} {:?} {:?} {} {:?} {pad_ui} {:?} {} {} {:?}", w.on_controls(), w.line, w.answers(), w.cursor, w.entry, w.figure(), oak.is_some(), nidoran.is_some(), (view.0 as i32, view.1 as i32));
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
                    let person = w.figure().and_then(|f| WelcomeScreen::figure_key(f, catalog.as_deref()));
                    let height = |key: &str, stand_in: f32| if installed(key) { catalog.as_deref().map_or(stand_in, |c| c.height(key)) } else { stand_in };
                    // A drawn figure's own height is the one its picture shows; else the catalog's, else the stand-in's.
                    let sized = |key: &str, pic: &Option<Pic>, stand_in: f32| pic.as_ref().map_or_else(|| height(key, stand_in), Pic::height_m);
                    let person_shown = person.map(|k| (k, person_pic(&pictures, k, oak.is_some())));
                    let mon_pic = person_pic(&pictures, NIDORAN_F, nidoran.is_some());
                    let people = person_shown.as_ref().map(|(k, pic)| Fig { kind: Kind::Person, height_m: sized(k, pic, stage_scale::PERSON_STAND_IN_M) });
                    let mon = w.nidoran_shown().then(|| Fig { kind: Kind::Pokemon, height_m: sized(NIDORAN_F, &mon_pic, stage_scale::NIDORAN_F_STAND_IN_M) });
                    let figures: Vec<Fig> = people.into_iter().chain(mon).collect();
                    let stage = Stage {
                        view,
                        person: people.zip(person_shown).map(|(f, (_, pic))| (f, oak.clone(), pic)),
                        mon: mon.map(|f| (f, nidoran.clone(), mon_pic)),
                    };
                    stage.draw(root, &kit, &figures);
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

/// The picture of `key` on the stage: how it sits against its model (None for a stand-in or when it is not drawn).
fn person_pic(pictures: &Portraits, key: &str, drawn: bool) -> Option<Pic> {
    drawn.then(|| pictures.stage_pic(key)).flatten()
}

/// Space between the stage's ground line and the text box above which it stands (logical pixels).
const STAGE_GAP: f32 = 18.;
/// How far apart the person and NIDORAN F stand (their drawn edges).
const FIGURE_GAP: f32 = 24.;
/// How far a person reaches each side of his feet, as a share of his height, when no picture shows it.
const PERSON_REACH: f32 = 0.3;

/// A figure on the stage: who it is, the picture it shows (None until drawn), and how a model's picture sits.
type Shown = (Fig, Option<Portrait>, Option<Pic>);

/// The welcome's stage (Y-13 to Y-15): the person and NIDORAN F at one scale, standing on one ground line.
struct Stage {
    /// The screen in logical pixels.
    view: (f32, f32),
    /// The person (OAK, the player, the rival).
    person: Option<Shown>,
    /// NIDORAN F while it is out.
    mon: Option<Shown>,
}

impl Stage {
    /// The ground line and the height a person may stand: from under the top margin to the text box.
    fn ground(&self) -> (f32, f32) {
        let ground = self.view.1 - t::TEXT_BOX_BOTTOM - t::TEXT_BOX_H - STAGE_GAP;
        (ground, ground - t::COLUMN_TOP)
    }

    fn draw(&self, root: &mut ChildSpawnerCommands, kit: &Kit, figures: &[Fig]) {
        let (ground, stage_h) = self.ground();
        let Some(k) = stage_scale::scale(figures, stage_h) else {
            // No person on the stage: the Pokémon alone fills its frame, as the choosing scene shows it (Y-15).
            if let Some((_, Some(picture), _)) = &self.mon {
                root.spawn(Node { position_type: PositionType::Absolute, width: percent(100.), top: px(t::COLUMN_TOP), justify_content: JustifyContent::Center, ..default() })
                    .with_children(|row| parts::big_disc(row, kit, Some(picture.clone())));
            }
            return;
        };
        let person_x = self.view.0 / 2.;
        let person_reach = match &self.person {
            Some((_, _, Some(pic))) => stage_scale::reach(pic, k),
            Some((f, _, None)) => (stage_scale::height_px(f, k) * PERSON_REACH, stage_scale::height_px(f, k) * PERSON_REACH),
            None => (0., 0.),
        };
        // NIDORAN F stands to his left (FireRed): its right edge a gap from his left edge.
        let mon_reach = self.mon.as_ref().map(|(f, _, pic)| match pic {
            Some(pic) => stage_scale::reach(pic, k),
            None => (stage_scale::height_px(f, k) / 2., stage_scale::height_px(f, k) / 2.),
        });
        let mon_x = mon_reach.map(|(_, right)| person_x - person_reach.0 - FIGURE_GAP - right);
        // One ground shadow line under everyone drawn.
        let mut edges: Vec<(f32, f32)> = vec![];
        if let Some((_, Some(_), _)) = &self.person {
            edges.push((person_x - person_reach.0, person_x + person_reach.1));
        }
        if let (Some((_, Some(_), _)), Some((l, r)), Some(x)) = (&self.mon, mon_reach, mon_x) {
            edges.push((x - l, x + r));
        }
        if let (Some(left), Some(right)) = (edges.iter().map(|e| e.0).reduce(f32::min), edges.iter().map(|e| e.1).reduce(f32::max)) {
            root.spawn((
                Node { position_type: PositionType::Absolute, left: px(left), top: px(ground - t::GROUND_H / 2.), width: px(right - left), height: px(t::GROUND_H), ..default() },
                BackgroundColor(t::GROUND_SHADOW),
                BorderRadius::all(px(t::GROUND_H / 2.)),
                BoxShadow(vec![ShadowStyle { color: t::GROUND_SHADOW, x_offset: px(0.), y_offset: px(0.), spread_radius: px(0.), blur_radius: px(t::GROUND_BLUR) }]),
            ));
        }
        if let (Some((f, Some(picture), pic)), Some(x)) = (&self.mon, mon_x) {
            figure(root, kit, picture, pic.as_ref(), stage_scale::height_px(f, k), k, x, ground);
        }
        if let Some((f, Some(picture), pic)) = &self.person {
            figure(root, kit, picture, pic.as_ref(), stage_scale::height_px(f, k), k, person_x, ground);
        }
    }
}

/// One figure standing with its feet at (`foot_x`, `ground`): its model's picture sized by the stage's scale `k`; a
/// stand-in (its other picture, or its letter) as high as the figure.
#[allow(clippy::too_many_arguments)]
fn figure(root: &mut ChildSpawnerCommands, kit: &Kit, picture: &Portrait, pic: Option<&Pic>, height: f32, k: f32, foot_x: f32, ground: f32) {
    match (picture, pic) {
        (Portrait::Model(img), Some(pic)) => {
            let at = stage_scale::place(pic, k, foot_x, ground);
            root.spawn((ImageNode::new(img.clone()), Node { position_type: PositionType::Absolute, left: px(at.left), top: px(at.top), width: px(at.side), height: px(at.side), ..default() }));
        }
        (Portrait::Letter(ch), _) => {
            root.spawn((
                Node { position_type: PositionType::Absolute, left: px(foot_x - height / 2.), top: px(ground - height), width: px(height), height: px(height), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                BackgroundColor(t::LETTER_DISC),
                BorderRadius::all(px(height / 2.)),
            ))
            .with_child(kit.text(t::Type { bold: true, size: height * 0.6 }, ch.to_string(), t::LETTER_INK));
        }
        (Portrait::Battle(img) | Portrait::Item(img) | Portrait::Model(img), _) => {
            root.spawn((ImageNode::new(img.clone()), Node { position_type: PositionType::Absolute, left: px(foot_x - height / 2.), top: px(ground - height), width: px(height), height: px(height), ..default() }));
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The controls page holds A while a figure whose model is installed is not drawn yet (pictures late: the page
    /// waits), lets it through once all are drawn, and never waits for a figure with no model (no models: no wait).
    #[test]
    fn the_first_page_waits_only_for_installed_figures_not_yet_drawn() {
        let keys = ["tr0004_00_doctor", "tr0023_00_green", "red", NIDORAN_F];
        let all = |_: &str| true;
        let none = |_: &str| false;
        assert!(!figures_drawn(keys, all, |k| k == "red"), "OAK, the rival and NIDORAN F not drawn yet: wait");
        assert!(figures_drawn(keys, all, all), "every picture drawn: go");
        assert!(figures_drawn(keys, none, none), "no models installed: no wait");
        assert!(figures_drawn(keys, |k| k == "red", |k| k == "red"), "only RED installed and drawn: go");
    }
}
