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
use super::stage_scale::{self, Kind, Pic, Slot};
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
    // A model counts when it is installed and its picture can be made (Y-13c): one that cannot is a missing model.
    let installed = |k: &str| catalog.as_deref().is_some_and(|c| c.has(k)) && !pictures.unmakeable(k);
    let keys: Vec<&str> = FIGURES.iter().filter_map(|g| firered_native_prototype::people_models::model_key_in(g, installed)).chain([NIDORAN_F]).collect();
    if !s.ready {
        s.waited += time.delta_secs();
        s.ready = figures_drawn(keys.iter().copied(), installed, |k| pictures.stage_pic(k).is_some()) || s.waited >= FIGURES_WAIT_MAX;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let pad_ui = pad.shows_pad();
    // The stage: who FireRed shows (OAK, the player, the rival) once that model is drawn (no stand-in picture of a
    // person), and NIDORAN F while it is out: its model's picture; its other picture (the ROM's, else its letter) only
    // when no model of it is installed, so a model on its way never shows as a letter.
    let person = w.figure().and_then(|f| WelcomeScreen::figure_key(f, catalog.as_deref()));
    let person_model = person.map(|k| model_of(installed(k), pictures.stage_pic(k)));
    let mon_model = w.nidoran_shown().then(|| model_of(installed(NIDORAN_F), pictures.stage_pic(NIDORAN_F)));
    // The picture each figure shows: its model's once drawn; NIDORAN F's other picture (the ROM's, else its letter) only
    // when its model is missing, so a model on its way never shows as a letter.
    let oak = person.zip(person_model).and_then(|(k, m)| matches!(m, Model::Drawn(_)).then(|| pictures.extra(k)).flatten());
    let nidoran = match mon_model {
        Some(Model::Drawn(_)) => pictures.extra(NIDORAN_F),
        Some(Model::Missing) => Some(portraits::fallback(&server, NIDORAN_F)),
        _ => None,
    };
    // The page's figures are all there: none is still on its way.
    s.stage_ready = s.ready && person_model != Some(Model::Coming) && mon_model != Some(Model::Coming);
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
                stage(root, &kit, view, (person_model, oak.clone()), (mon_model, nidoran.clone()));
                root.spawn(Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), bottom: px(t::TEXT_BOX_BOTTOM), justify_content: JustifyContent::Center, ..default() })
                    .with_children(|b| parts::text_box(b, &kit, None, &w.line, t::TEXT_BOX_W, w.answers().is_empty().then_some(ok)));
                let answers = w.answers();
                if !answers.is_empty() {
                    // FireRed's answer box stands at the right, above the text box: its right edge on the box's.
                    root.spawn(Node {
                        position_type: PositionType::Absolute,
                        right: percent(50.),
                        margin: UiRect::right(px(-t::TEXT_BOX_W / 2.)),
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

/// What a figure's model is for the stage: its picture drawn (and how it sits), missing (not installed, or its picture
/// cannot be made: Y-13c), or still on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Model {
    Drawn(Pic),
    Missing,
    Coming,
}

fn model_of(usable: bool, pic: Option<Pic>) -> Model {
    match pic {
        Some(p) if usable && p.model_h.is_finite() && p.model_h > 0. => Model::Drawn(p),
        _ if !usable || pic.is_some() => Model::Missing,
        _ => Model::Coming,
    }
}

/// The stage's figures for the shared layout: a person (nothing of him is drawn when his model is missing or on its
/// way, but the scale still comes from his stand-in) and NIDORAN F (its stand-in is drawn when its model is missing).
fn slots(person: Option<Model>, mon: Option<Model>) -> Vec<Slot> {
    let person = person.map(|m| match m {
        Model::Drawn(p) => Slot::of(Kind::Person, Some(p), stage_scale::PERSON_STAND_IN_M, true),
        _ => Slot::of(Kind::Person, None, stage_scale::PERSON_STAND_IN_M, false),
    });
    let mon = mon.map(|m| match m {
        Model::Drawn(p) => Slot::of(Kind::Pokemon, Some(p), stage_scale::NIDORAN_F_STAND_IN_M, true),
        Model::Missing => Slot::of(Kind::Pokemon, None, stage_scale::NIDORAN_F_STAND_IN_M, true),
        Model::Coming => Slot::of(Kind::Pokemon, None, stage_scale::NIDORAN_F_STAND_IN_M, false),
    });
    person.into_iter().chain(mon).collect()
}

/// The room of the welcome's stage on a screen of `view` logical pixels: from under the top margin to the text box.
fn area(view: (f32, f32)) -> stage_scale::Area {
    stage_scale::Area::of_screen(view.0, view.1, t::COLUMN_TOP, t::TEXT_BOX_BOTTOM + t::TEXT_BOX_H)
}

/// Draws the welcome's stage (Y-13 to Y-15): the figures from the shared layout, one ground shadow line under them.
fn stage(root: &mut ChildSpawnerCommands, kit: &Kit, view: (f32, f32), person: (Option<Model>, Option<Portrait>), mon: (Option<Model>, Option<Portrait>)) {
    let slots = slots(person.0, mon.0);
    if person.0.is_none() {
        // No person on the stage: the Pokémon alone fills its frame, as the choosing scene shows it (Y-15).
        if let Some(picture) = mon.1 {
            root.spawn(Node { position_type: PositionType::Absolute, width: percent(100.), top: px(t::COLUMN_TOP), justify_content: JustifyContent::Center, ..default() })
                .with_children(|row| parts::big_disc(row, kit, Some(picture)));
        }
        return;
    }
    let Some(layout) = stage_scale::layout(area(view), &slots) else { return };
    if let Some((left, right)) = layout.shadow {
        root.spawn((
            Node { position_type: PositionType::Absolute, left: px(left), top: px(layout.ground - t::GROUND_H / 2.), width: px(right - left), height: px(t::GROUND_H), ..default() },
            BackgroundColor(t::GROUND_SHADOW),
            BorderRadius::all(px(t::GROUND_H / 2.)),
            BoxShadow(vec![ShadowStyle { color: t::GROUND_SHADOW, x_offset: px(0.), y_offset: px(0.), spread_radius: px(0.), blur_radius: px(t::GROUND_BLUR) }]),
        ));
    }
    // The figures in the slots' order: the person, then NIDORAN F.
    let pictures = [person.1, mon.1];
    let order = [person.0.is_some(), mon.0.is_some()];
    let mut next = 0;
    for (i, present) in order.iter().enumerate() {
        if !*present {
            continue;
        }
        let (st, picture) = (&layout.standing[next], &pictures[i]);
        next += 1;
        if let (true, Some(picture)) = (st.shown, picture) {
            figure(root, kit, picture, st, layout.ground);
        }
    }
}

/// One figure standing where the layout says: its model's picture in its placed square; a stand-in (its other picture,
/// or its letter) as high as the figure.
fn figure(root: &mut ChildSpawnerCommands, kit: &Kit, picture: &Portrait, st: &stage_scale::Standing, ground: f32) {
    let height = st.height_px;
    match (picture, st.square) {
        (Portrait::Model(img), Some(at)) => {
            root.spawn((ImageNode::new(img.clone()), Node { position_type: PositionType::Absolute, left: px(at.left), top: px(at.top), width: px(at.side), height: px(at.side), ..default() }));
        }
        (Portrait::Letter(ch), _) => {
            root.spawn((
                Node { position_type: PositionType::Absolute, left: px(st.foot_x - height / 2.), top: px(ground - height), width: px(height), height: px(height), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                BackgroundColor(t::LETTER_DISC),
                BorderRadius::all(px(height / 2.)),
            ))
            .with_child(kit.text(t::Type { bold: true, size: height * 0.6 }, ch.to_string(), t::LETTER_INK));
        }
        (Portrait::Battle(img) | Portrait::Item(img) | Portrait::Model(img), _) => {
            root.spawn((ImageNode::new(img.clone()), Node { position_type: PositionType::Absolute, left: px(st.foot_x - height / 2.), top: px(ground - height), width: px(height), height: px(height), ..default() }));
        }
    }
}

/// Y-4's one controls page: FireRed's words for each button, the button named for the device in use.
fn controls_page(root: &mut ChildSpawnerCommands, kit: &Kit, intro: &Intro, pad: &Pad) {
    let words = |label: &str| intro.pages(label, "", "").map(|p| p.join(" ").replace('\n', " ")).unwrap_or_default();
    root.spawn(Node { width: percent(100.), height: percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })
        .with_children(|centre| {
            parts::panel(centre, Node { width: px(t::CONTROLS_PAGE_W), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |p| {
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
    use bevy::math::Vec2;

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
    fn drawn(model_h: f32) -> Pic {
        Pic { span_m: model_h * 1.3, foot: Vec2::new(256., 400.), drawn: [180, 100, 330, 410], model_h }
    }
    fn lay(view: (f32, f32), person: Option<Model>, mon: Option<Model>) -> Option<stage_scale::Layout> {
        stage_scale::layout(area(view), &slots(person, mon))
    }

    /// OAK (1.75 m) with NIDORAN F (0.42 m) drawn: the person fills the stage from the top margin to the text box,
    /// NIDORAN F stands at the models' ratio, left of him, on the same ground line.
    #[test]
    fn oak_with_nidoran_stands_at_the_models_sizes_in_the_welcome() {
        let l = lay((1280., 720.), Some(Model::Drawn(drawn(1.75))), Some(Model::Drawn(drawn(0.42)))).unwrap();
        let a = area((1280., 720.));
        assert!((l.standing[0].height_px - (a.ground - a.top)).abs() < 0.01);
        assert!((l.standing[1].height_px / l.standing[0].height_px - 0.42 / 1.75).abs() < 1e-4);
        assert!(l.standing[1].foot_x < l.standing[0].foot_x);
        assert!(l.standing.iter().all(|s| s.shown && s.square.is_some()));
        // The text box is below the ground line.
        assert!(l.ground < 720. - t::TEXT_BOX_BOTTOM - t::TEXT_BOX_H);
    }

    /// A model that is missing, or whose picture cannot be made, is the stand-in (Y-13c): NIDORAN F is drawn as the
    /// other picture at 0.4 m against a person's stand-in 1.7 m; a person is not drawn but sets the scale.
    #[test]
    fn a_missing_model_is_the_stand_in_on_the_stage() {
        let a = area((1280., 720.));
        let l = lay((1280., 720.), Some(Model::Drawn(drawn(1.75))), Some(Model::Missing)).unwrap();
        assert!(l.standing[1].shown && l.standing[1].square.is_none());
        assert!((l.standing[1].height_px / l.standing[0].height_px - 0.4 / 1.75).abs() < 1e-4);
        let l = lay((1280., 720.), Some(Model::Missing), Some(Model::Drawn(drawn(0.42)))).unwrap();
        assert!(!l.standing[0].shown && l.standing[1].shown);
        assert!((l.standing[0].height_px - (a.ground - a.top)).abs() < 0.01);
        assert!((l.standing[1].height_px / l.standing[0].height_px - 0.42 / 1.7).abs() < 1e-4);
        // On its way, nothing of it is drawn.
        let l = lay((1280., 720.), Some(Model::Drawn(drawn(1.75))), Some(Model::Coming)).unwrap();
        assert!(!l.standing[1].shown);
        // A picture that says no height is a missing model.
        assert_eq!(model_of(true, Some(drawn(0.))), Model::Missing);
        assert_eq!(model_of(true, None), Model::Coming);
        assert_eq!(model_of(false, Some(drawn(1.))), Model::Missing);
        assert!(matches!(model_of(true, Some(drawn(1.))), Model::Drawn(_)));
    }

    /// At any window size the welcome's figures are inside the screen and above the text box, or not drawn at all.
    #[test]
    fn the_welcomes_figures_are_inside_the_screen_at_every_window_size() {
        for w in (1..=50).map(|i| i as f32 * 50.) {
            for h in (1..=40).map(|i| i as f32 * 40.) {
                let Some(l) = lay((w, h), Some(Model::Drawn(drawn(1.75))), Some(Model::Drawn(drawn(0.42)))) else { continue };
                assert!(l.k > 0. && l.k.is_finite(), "{w} x {h}");
                assert!(l.ground <= h - t::TEXT_BOX_BOTTOM - t::TEXT_BOX_H && l.ground > t::COLUMN_TOP, "{w} x {h}");
                for st in &l.standing {
                    assert!(st.height_px > 0. && st.height_px <= l.ground - t::COLUMN_TOP + 0.01, "{w} x {h}");
                    let sq = st.square.unwrap();
                    assert!(st.foot_x > 0. && st.foot_x < w, "{w} x {h}");
                    assert!(sq.side > 0.);
                }
                let (a, b) = l.shadow.unwrap();
                assert!(a >= -0.01 && b <= w + 0.01, "{w} x {h}");
            }
        }
        // Too short for any room above the text box: nothing is drawn.
        assert!(lay((1280., 250.), Some(Model::Drawn(drawn(1.75))), None).is_none());
    }

    /// With no person the stage's layout is None (the Pokémon alone fills its frame, Y-15).
    #[test]
    fn a_pokemon_alone_has_no_stage_scale() {
        assert!(lay((1280., 720.), None, Some(Model::Drawn(drawn(0.42)))).is_none());
    }
}
