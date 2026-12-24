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
    /// The cries still to sound, one after another (hall_of_fame.c 528, 879): each member's, in the record's order.
    cries: std::collections::VecDeque<u16>,
    root: Option<Entity>,
    drawn: Option<String>,
}

/// What the screen's sounds are when a record is shown (hall_of_fame.c): a new entry plays MUS_HALL_OF_FAME (353) and SE_SAVE as it is written (466); the PC's
/// shows the record without them; every member's cry sounds in turn (528, 879); leaving a new entry sounds the applause (573).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Cues {
    pub song: Option<u16>,
    pub on_open: Vec<&'static str>,
    pub cries: Vec<u16>,
    pub on_close: Vec<&'static str>,
}

pub(super) fn cues(pc: bool, corrupted: bool, team: &[u16]) -> Cues {
    if corrupted {
        return Cues { song: None, on_open: vec![], cries: vec![], on_close: vec![] };
    }
    Cues { song: (!pc).then_some(286), on_open: if pc { vec![] } else { vec!["save"] }, cries: team.to_vec(), on_close: if pc { vec![] } else { vec!["applause"] } }
}

impl HallOfFameScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

fn close(screen: &mut HallOfFameScreen, field: &mut field_screen::Field, hand: &mut super::hand_back::HandBack) {
    screen.open = false;
    screen.just_closed = true;
    screen.cries.clear();
    for hook in cues(screen.pc, screen.corrupted, &[]).on_close {
        super::sound_device::ask(hook);
    }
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
    (mut script, mut sound): (Option<ResMut<super::script_music::ScriptMusic>>, Option<ResMut<super::sound_device::SoundPlayer>>),
) {
    screen.just_closed = false;
    // The cries sound one after another (a new one when the last has ended).
    if let Some(sound) = sound.as_mut() {
        if !sound.sounds.cry_waiting() {
            if let Some(species) = screen.cries.pop_front() {
                sound.sounds.cry(species, firered_native_prototype::sound::CryMode::Normal, 0);
            }
        }
    }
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
            if records > 0 {
                screen.index = records - 1;
            }
            let team: Vec<u16> = session.state.hall_of_fame.get(screen.index).map_or(vec![], |r| r.team.iter().map(|m| m.species).collect());
            let cues = cues(screen.pc, screen.corrupted, &team);
            if let (Some(song), Some(script)) = (cues.song, script.as_mut()) {
                script.command(super::script_music::Cmd::Play { song, save: false }, 0);
            }
            for hook in cues.on_open {
                super::sound_device::ask(hook);
            }
            screen.cries = cues.cries.into();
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

/// The key a member of a record is drawn by: its look's, the key every other screen draws a Pokemon by (`models::pokemon_key`: an UNOWN's
/// letter, DEOXYS's ATTACK Forme, its regional form, in its shiny colours when it is shiny); the record keeps the whole Pokemon (core.rs
/// `HofRecord`). So a member on the team now is drawn by the team's own picture, and one with no model by its look's FireRed front
/// (`portraits::pick`). The kind-and-form key alone drew a shiny Pokemon with no model as its kind's plain front, every UNOWN as its A and
/// DEOXYS as its Normal Forme.
fn member_key(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> String {
    models::pokemon_key(data, m)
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
    let pictures: Vec<Portrait> = record.team.iter().map(|m| portraits.of_kind(&server, &member_key(&session.data, m))).collect();
    let models_ready = pictures.iter().filter(|p| matches!(p, Portrait::Model(_))).count();
    let pad_ui = pad.shows_pad();
    // The induction shows the player after the team (Task_Hof_DisplayPlayer); the PC's records do not.
    let player = (!screen.pc).then(|| (portraits.trainer(), session.state.player_name().to_string(), format!("IDNo. {:05}", session.state.trainer_id & 0xFFFF)));
    let player_ready = player.as_ref().is_some_and(|p| p.0.is_some());
    let state = format!("{} {} {} {pad_ui} {models_ready} {player_ready}", screen.index, screen.pc, session.state.hall_of_fame.len());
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
                if let Some((picture, name, id)) = &player {
                    parts::panel(body, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }, |p| {
                        if let Some(Portrait::Model(img)) = picture {
                            p.spawn((ImageNode::new(img.clone()), Node { width: px(PICTURE), height: px(PICTURE), ..default() }));
                        }
                        p.spawn(kit.text(t::ROW_NAME, name.clone(), t::INK));
                        p.spawn(kit.text(t::BODY, id.clone(), t::INK));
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
    /// Audio census must-fix 9: the Hall of Fame's song, SE_SAVE, each member's cry and the applause when a new entry is made; the PC's record has the cries only;
    /// the corrupted line none.
    #[test]
    fn a_new_entry_has_its_song_save_cries_and_applause_the_pcs_record_only_the_cries() {
        let new = super::cues(false, false, &[25, 4]);
        assert_eq!((new.song, new.on_open.as_slice(), new.cries.as_slice(), new.on_close.as_slice()), (Some(286), &["save"][..], &[25, 4][..], &["applause"][..]));
        let pc = super::cues(true, false, &[25]);
        assert_eq!((pc.song, pc.on_open.len(), pc.cries.as_slice(), pc.on_close.len()), (None, 0, &[25][..], 0));
        let bad = super::cues(true, true, &[]);
        assert_eq!((bad.song, bad.on_open.len(), bad.cries.len(), bad.on_close.len()), (None, 0, 0, 0));
    }

    use firered_native_prototype::core::{Data, OtId, Pokemon, Rng};
    use crate::portraits::{pick, Pick};

    /// BUG-746d339c (#814): a record's member is drawn by its look, as the other screens draw it. Without the Brilliant Diamond files a shiny
    /// CHIKORITA is its shiny front, an UNOWN its own letter's front (plain and shiny), DEOXYS its ATTACK Forme's; a plain one its plain front.
    /// The files are the ones Setup makes from the player's FireRed file (tools/battle-art-files.txt). The old rule (`species_form_key`) gave
    /// the kind's plain front for each.
    #[test]
    fn a_record_s_member_is_drawn_by_its_look_and_its_shiny_colours() {
        let data = Data::source();
        let files: std::collections::HashSet<String> = include_str!("../tools/battle-art-files.txt").lines().map(|f| format!("battle/{f}")).collect();
        let has = |f: &str| files.contains(f);
        // Shiny when the ids and personality give 0 (FireRed's rule, under any odds); plain with ids far from the personality.
        let mon = |kind: &str, personality: u32, shiny: bool| {
            let mut m = Pokemon::create(&data, &mut Rng { state: 7, calls: 0 }, data.ids[kind], 50, 0, Some(personality), OtId::Player, 1).unwrap();
            m.personality = personality;
            m.ot_id = if shiny { personality } else { personality ^ 0x8000_0000 };
            assert_eq!(m.is_shiny(), shiny, "{kind}");
            m
        };
        let front = |m: &Pokemon| pick(has, &super::member_key(&data, m));
        assert_eq!(front(&mon("SPECIES_CHIKORITA", 0, true)), Pick::Front("battle/chikorita_front_shiny.png".into()));
        assert_eq!(front(&mon("SPECIES_CHIKORITA", 0, false)), Pick::Front("battle/chikorita_front.png".into()));
        // UNOWN's letter is its personality's (GET_UNOWN_LETTER): 1 is B.
        assert_eq!(front(&mon("SPECIES_UNOWN", 1, false)), Pick::Front("battle/unown_b_front.png".into()));
        assert_eq!(front(&mon("SPECIES_UNOWN", 1, true)), Pick::Front("battle/unown_b_front_shiny.png".into()));
        assert_eq!(front(&mon("SPECIES_DEOXYS", 0, false)), Pick::Front("battle/deoxys_attack_front.png".into()));
        assert_eq!(front(&mon("SPECIES_DEOXYS", 0, true)), Pick::Front("battle/deoxys_attack_front_shiny.png".into()));
        // The old rule's answer, for the record: the kind's plain front whatever the member is.
        let m = mon("SPECIES_UNOWN", 1, true);
        assert_eq!(pick(has, &crate::models::species_form_key(&data, m.species, m.form)), Pick::Front("battle/unown_front.png".into()));
    }
}

#[cfg(test)]
mod inducted_tests {
    use super::*;

    /// Task_Hof_DisplayPlayer (hall_of_fame.c 600-640): after the team the induction shows the player, with name and ID number.
    /// The PC's records show the team alone.
    #[test]
    fn a_new_entry_shows_the_player_and_the_pcs_record_does_not() {
        for (pc, shown) in [(false, true), (true, false)] {
            let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
            let mut game = firered_native_prototype::Game::new(&world, "pallet");
            let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
            session.state.girl = true;
            session.state.trainer_id = 0x1234_5678;
            session.state.enter_hall_of_fame();
            let name = session.state.player_name().to_string();
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Image>();
            app.insert_resource(session)
                .insert_resource(Fonts { bold: Handle::default(), medium: Handle::default() })
                .insert_resource(Icons::default())
                .init_resource::<super::super::gamepad::Pad>()
                .init_resource::<portraits::Portraits>()
                .insert_resource(HallOfFameScreen { open: true, pc, ..Default::default() })
                .add_systems(Update, draw);
            app.update();
            let w = app.world_mut();
            let texts: Vec<String> = w.query::<&Text>().iter(w).map(|t| t.0.clone()).collect();
            assert_eq!(texts.iter().any(|t| *t == name), shown, "pc {pc}: {texts:?}");
            assert_eq!(texts.iter().any(|t| t == "IDNo. 22136"), shown, "pc {pc}: {texts:?}");
        }
    }
}
