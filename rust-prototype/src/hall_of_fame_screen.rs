//! The HALL OF FAME's record screen (0.21.0, hall_of_fame.c): the team that has just entered it, and, from the PC's HALL OF FAME row
//! (`special HallOfFamePCBeginFade`), every team that ever did, the newest first. Each Pokemon is drawn as its 3D model (the card portraits'
//! pictures, portraits.rs: a kind that is on the team now is drawn by its model, another by FireRed's own battle picture, else its letter) with
//! its name and level, the time played under them. The records are the game's own (core.rs `State::hall_of_fame`).
//!
//! The script's `waitstate` waits while the screen is up. A or B closes it; from the PC, left and right turn to the older and the newer team.
//! From the PC with no record, FireRed's screen says its corrupted-data line (hall_of_fame.c 969-982 Task_HofPC_PrintDataIsCorrupted:
//! "A EXIT" in the top bar, gText_HOFCorrupted in the dialogue frame) and only A leaves (Task_HofPC_ExitOnButtonPress).
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit, Portrait};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{field_screen, models, portraits};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;

/// A model's picture, in pixels (a team of six side by side fits a 1280 wide window).
const PICTURE: f32 = 190.;

#[derive(Resource, Default)]
pub(super) struct HallOfFameScreen {
    pub open: bool,
    pub just_closed: bool,
    /// The record shown (an index into `State::hall_of_fame`; the newest is the last).
    pub index: usize,
    /// Opened from the PC: the other records can be turned to.
    pub pc: bool,
    /// Opened from the PC with no record (Task_HofPC_PrintDataIsCorrupted): FireRed's line, and A alone leaves.
    pub corrupted: bool,
    root: Option<Entity>,
    drawn: Option<String>,
}

impl HallOfFameScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

fn close(screen: &mut HallOfFameScreen, field: &mut field_screen::Field, hand: &mut super::hand_back::HandBack) {
    screen.open = false;
    screen.just_closed = true;
    field.hall_of_fame = 0;
    hand.by_key();
}

/// Opens when the field asks (`EnterHallOfFame`, or the PC's row), turns between the records, and answers A and B.
pub(super) fn controls(
    mut screen: ResMut<HallOfFameScreen>,
    keys: Res<ButtonInput<KeyCode>>,
    mut hand: ResMut<super::hand_back::HandBack>,
    session: Res<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
) {
    screen.just_closed = false;
    if !screen.open {
        if field.hall_of_fame == 1 {
            let records = session.state.hall_of_fame.len();
            if records == 0 && !field.hof_pc {
                // Nothing recorded: the script goes on.
                field.hall_of_fame = 0;
                return;
            }
            screen.open = true;
            screen.pc = field.hof_pc;
            screen.corrupted = records == 0;
            screen.index = records.saturating_sub(1);
            field.hall_of_fame = 2;
        }
        return;
    }
    if hand.keys_used() {
        return;
    }
    let pressed = |codes: &[KeyCode]| codes.iter().any(|k| keys.just_pressed(*k));
    // Task_HofPC_ExitOnButtonPress: JOY_NEW(A_BUTTON) only.
    if screen.corrupted {
        if pressed(&[KeyCode::Space, KeyCode::Enter]) {
            screen.corrupted = false;
            close(&mut screen, &mut field, &mut hand);
        }
        return;
    }
    let records = session.state.hall_of_fame.len();
    if screen.pc && pressed(&[KeyCode::ArrowLeft, KeyCode::KeyA]) && screen.index > 0 {
        screen.index -= 1;
        hand.by_key();
        return;
    }
    if screen.pc && pressed(&[KeyCode::ArrowRight, KeyCode::KeyD]) && screen.index + 1 < records {
        screen.index += 1;
        hand.by_key();
        return;
    }
    if pressed(&[KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape, KeyCode::Space, KeyCode::Enter]) {
        close(&mut screen, &mut field, &mut hand);
    }
}

/// "3:07" for seconds played (hours and minutes, as the Trainer Card has them).
pub(super) fn played(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 3600, seconds / 60 % 60)
}

/// gText_HOFCorrupted (strings.c 106): the HALL OF FAME's PC screen with no record.
pub(super) const CORRUPTED_LINE: &str = "The HALL OF FAME data is\ncorrupted.";

/// The PC's screen with no record (Task_HofPC_PrintDataIsCorrupted): the screen's own backdrop and header, "A EXIT" (gText_ABUTTONExit, the top
/// bar's words, as the prompt bar every screen of this game has), and the line in a text box.
fn draw_corrupted(c: &mut Commands, screen: &mut HallOfFameScreen, fonts: &Fonts, icons: &Icons, pad: &super::gamepad::Pad) {
    let pad_ui = pad.shows_pad();
    let state = format!("corrupted {pad_ui}");
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let kit = Kit { fonts, icons, mock: false };
    let ok = if pad_ui { pad.name(Gb::South) } else { super::prompt_keys::OK };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, Accent::Gold, Icon::Trainer, "HALL OF FAME", |_| {});
            root.spawn(Node { flex_grow: 1., padding: UiRect::all(px(t::MARGIN)), flex_direction: FlexDirection::Column, justify_content: JustifyContent::FlexEnd, align_items: AlignItems::Center, ..default() })
                .with_children(|body| parts::text_box(body, &kit, None, CORRUPTED_LINE, t::TEXT_BOX_W, None));
            parts::prompt_bar(root, &kit, &[(ok, "EXIT")]);
        })
        .id();
    screen.root = Some(root);
}

/// Draws the record while the screen is open.
pub(super) fn draw(
    mut c: Commands,
    mut screen: ResMut<HallOfFameScreen>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    server: Res<AssetServer>,
    portraits: Res<portraits::Portraits>,
) {
    let screen = &mut *screen;
    if !screen.open {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    if screen.corrupted {
        draw_corrupted(&mut c, screen, &fonts, &icons, &pad);
        return;
    }
    let Some(record) = session.state.hall_of_fame.get(screen.index) else { return };
    let pictures: Vec<Portrait> =
        record.team.iter().map(|m| portraits.of_kind(&server, &models::species_form_key(&session.data, m.species, m.form))).collect();
    let models_ready = pictures.iter().filter(|p| matches!(p, Portrait::Model(_))).count();
    let pad_ui = pad.shows_pad();
    let state = format!("{} {} {} {pad_ui} {models_ready}", screen.index, screen.pc, session.state.hall_of_fame.len());
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let ok = if pad_ui { pad.name(Gb::South) } else { super::prompt_keys::OK };
    let total = session.state.hall_of_fame.len();
    let line = if screen.pc {
        format!("Record {} of {total}: {} played. Left and right turn to the other teams.", screen.index + 1, played(record.play_seconds))
    } else {
        format!("{} played.", played(record.play_seconds))
    };
    let names: Vec<(String, u8)> = record.team.iter().map(|m| (m.nickname.clone().unwrap_or_else(|| session.data.species_label(m.species)), m.level)).collect();
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, Accent::Gold, Icon::Trainer, "HALL OF FAME", |_| {});
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::all(px(t::MARGIN)),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: px(12.),
                row_gap: px(12.),
                ..default()
            })
            .with_children(|body| {
                for (picture, (name, level)) in pictures.iter().zip(&names) {
                    parts::panel(body, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }, |p| {
                        match picture {
                            Portrait::Model(img) | Portrait::Battle(img) | Portrait::Item(img) => {
                                p.spawn((ImageNode::new(img.clone()), Node { width: px(PICTURE), height: px(PICTURE), ..default() }));
                            }
                            Portrait::Icon(img) => {
                                // FireRed's 32 by 32 party icon (the first of its two frames), in the middle of the disc.
                                p.spawn(Node { width: px(PICTURE), height: px(PICTURE), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() })
                                    .with_child((parts::mon_icon_image(img.clone(), t::UNTINTED), Node { width: px(32.), height: px(32.), ..default() }));
                            }
                            Portrait::Letter(ch) => {
                                p.spawn(Node { width: px(PICTURE), height: px(PICTURE), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() })
                                    .with_child(kit.text(t::DETAIL_NAME, ch.to_string(), t::INK));
                            }
                        }
                        p.spawn(kit.text(t::ROW_NAME, name.clone(), t::INK));
                        p.spawn(kit.text(t::BODY, format!("Lv. {level}"), t::INK));
                    });
                }
            });
            parts::help_line(root, &kit, &line);
            parts::prompt_bar(root, &kit, &[(ok, "CLOSE")]);
        })
        .id();
    screen.root = Some(root);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The PC's HALL OF FAME row with no record (hof_pc.c, hall_of_fame.c 969-982): the screen fades to black and the script waits; when the
    /// fade is over the screen opens with FireRed's corrupted-data line; B does nothing, A leaves, and the field's wait is over.
    #[test]
    fn with_no_record_the_pc_row_fades_and_shows_the_corrupted_line_until_a() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "viridian_center");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
        assert!(session.state.hall_of_fame.is_empty());
        let mut field = field_screen::Field::new(0);
        field.hof_pc = true;
        field.hof_fade = true;
        field.fade.start(super::super::script_music::FADE_TO_BLACK, 0);
        let mut app = App::new();
        app.insert_resource(session)
            .init_resource::<HallOfFameScreen>()
            .init_resource::<super::super::hand_back::HandBack>()
            .insert_resource(ButtonInput::<KeyCode>::default());
        // The fade runs: the script waits and no screen is asked for yet.
        assert!(field_screen::hof_pc_waits(&mut field));
        assert_eq!(field.hall_of_fame, 0);
        while field.fade.active() {
            field.fade.tick(1.);
            assert!(field_screen::hof_pc_waits(&mut field));
        }
        assert!(field.fade.is_held(), "the screen stays black under the HALL OF FAME's screen");
        assert_eq!((field.hall_of_fame, field.hof_fade), (1, false), "the fade over, the screen is asked for");
        app.insert_resource(field);
        app.add_systems(Update, (super::super::hand_back::new_frame, controls).chain());
        fn key(app: &mut App, k: Option<KeyCode>) {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            if let Some(k) = k {
                input.press(k);
            }
            app.update();
        }
        key(&mut app, None);
        let shown = |app: &App| {
            let s = app.world().resource::<HallOfFameScreen>();
            (s.open, s.corrupted, s.pc, app.world().resource::<field_screen::Field>().hall_of_fame)
        };
        assert_eq!(shown(&app), (true, true, true, 2), "the PC's screen with no record");
        for k in [KeyCode::ShiftLeft, KeyCode::Escape, KeyCode::Backspace, KeyCode::ArrowLeft, KeyCode::ArrowRight] {
            key(&mut app, Some(k));
            assert_eq!(shown(&app), (true, true, true, 2), "{k:?} does not leave: A alone does (Task_HofPC_ExitOnButtonPress)");
        }
        key(&mut app, Some(KeyCode::Space));
        assert_eq!(shown(&app), (false, false, true, 0), "A leaves, and the script's waitstate is over");
        assert_eq!(CORRUPTED_LINE, "The HALL OF FAME data is\ncorrupted.");
    }
}
