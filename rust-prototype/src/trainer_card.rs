//! The Trainer Card (menu look step L5, BL-2980; designs BL-2961 section 5, BL-2871 5.3): the start menu's
//! RED entry. A gold header and one wide panel styled as a card with FireRed's labels (trainer_card.c):
//! NAME, IDNo., MONEY, POKéDEX (the number caught), TIME, and the eight badges as discs that fill in once
//! won (FLAG_BADGE01_GET to FLAG_BADGE08_GET). A turns the card over (trainer_card.c: A flips it) to its back: the name and the
//! photo the Game Corner's printer left, six icons in the print's tint (photo.rs); B closes it and the menu comes back. The date the
//! adventure started (BL-2871 5.3) needs a save field and comes with M2's save fields.
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;

/// FireRed's eight badges, in order (strings.c gText_Boulderbadge ...).
pub(super) const BADGES: [&str; 8] =
    ["BOULDERBADGE", "CASCADEBADGE", "THUNDERBADGE", "RAINBOWBADGE", "SOULBADGE", "MARSHBADGE", "VOLCANOBADGE", "EARTHBADGE"];
/// FLAG_BADGE01_GET (SYS_FLAGS + 0x20, SYS_FLAGS = 0x800).
pub(super) const FIRST_BADGE_FLAG: u16 = 0x820;

/// Badge `n`'s picture (1 to 8) under the assets folder: FireRed's own, when Setup made it (tools/import_item_icons.py); else the card draws its disc.
fn badge_picture(assets: &std::path::Path, n: usize) -> Option<String> {
    let file = format!("items/badges/{n}.png");
    assets.join(&file).is_file().then_some(file)
}

/// The name under badge `i` (0 to 7): FireRed's without its "BADGE".
fn short_name(i: usize) -> &'static str {
    BADGES[i].trim_end_matches("BADGE")
}

/// The line under the card. The badges carry their own names, so the front says something only while there are none.
fn help(shown: &Shown) -> &'static str {
    if shown.back {
        if shown.photo_kinds.iter().all(|k| *k == 0) { "No photo has been printed." } else { "The photo from the Game Corner's printer." }
    } else if shown.badges.contains(&true) {
        ""
    } else {
        "No BADGES yet."
    }
}

/// What the card shows, as label and value, and the badges won.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub rows: Vec<(String, String)>,
    pub badges: [bool; 8],
    /// RED's picture is drawn beside the facts (BL-3025 point 4); without his model the card has none.
    pub picture: bool,
    /// The card's back, turned over by A: the photo of six icons with the print's tint (photo.rs); `kinds` are all 0 before one is printed.
    pub back: bool,
    pub photo_tint: u16,
    pub photo_kinds: [u16; 6],
}

#[derive(Resource, Default)]
pub(super) struct TrainerCard {
    pub open: bool,
    pub just_closed: bool,
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
    /// The card is turned over to its back.
    pub back: bool,
}

impl TrainerCard {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
}

/// The card's lines from the save.
pub(super) fn shown(session: &persistence::Session) -> Shown {
    let st = &session.state;
    let mut badges = [false; 8];
    for (i, b) in badges.iter_mut().enumerate() {
        *b = st.events.flag_get(FIRST_BADGE_FLAG + i as u16);
    }
    // trainer_card.c's FRLG stars: the HALL OF FAME, the Kanto dex, the National dex (and 200 berries with 200 jumps, whose minigames
    // are not in the game: those records stay 0). Shown as a row once one is earned.
    let records = firered_native_prototype::card_stars::Records { hall_of_fame: st.hall_of_fame_entries() > 0, ..Default::default() };
    let stars = firered_native_prototype::card_stars::stars(records, |n| st.pokedex.caught_national(n));
    let mut rows = vec![
        ("NAME".into(), st.player_name().into()),
        ("IDNo.".into(), format!("{:05}", st.trainer_id & 0xFFFF)),
        ("MONEY".into(), firered_native_prototype::money(st.money)),
        ("POKéDEX".into(), st.pokedex.count(true, st.national_pokedex_enabled()).to_string()),
        ("TIME".into(), super::start_menu::play_clock(st.play_seconds)),
    ];
    if stars > 0 {
        rows.push(firered_native_prototype::card_stars::row(stars));
    }
    // 0.25.0 MT-7: the Master Trainers' title the player picked (the newest, or the GRAND MASTER when all are won).
    if let Some(title) = firered_native_prototype::master_trainers::card_title(st, &session.data) {
        rows.push(("TITLE".into(), title));
    }
    Shown {
        rows,
        badges,
        picture: false,
        back: false,
        photo_tint: st.events.var_get(firered_native_prototype::photo::TINT_VAR).unwrap_or(0),
        photo_kinds: firered_native_prototype::photo::icons(|v| st.events.var_get(v).unwrap_or(0)),
    }
}

/// A (Space, Enter) turns the card over and back (trainer_card.c: A flips it); B (Shift, Backspace, Esc) closes it.
pub(super) fn controls(mut card: ResMut<TrainerCard>, keys: Res<ButtonInput<KeyCode>>, mut hand: ResMut<super::hand_back::HandBack>) {
    card.just_closed = false;
    if !card.open || hand.keys_used() {
        return;
    }
    if [KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape].iter().any(|k| keys.just_pressed(*k)) {
        card.open = false;
        card.back = false;
        card.just_closed = true;
        hand.by_key();
    } else if [KeyCode::Space, KeyCode::Enter].iter().any(|k| keys.just_pressed(*k)) {
        card.back = !card.back;
        hand.by_key();
    }
}

/// Draws the card while it is open.
pub(super) fn draw(
    mut c: Commands,
    mut card: ResMut<TrainerCard>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    portraits: Res<super::portraits::Portraits>,
    server: Res<AssetServer>,
) {
    let card = &mut *card;
    if !card.open {
        if let Some(root) = card.root.take() {
            c.entity(root).despawn();
        }
        card.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let mut shown = shown(&session);
    let picture = portraits.trainer();
    shown.picture = picture.is_some();
    shown.back = card.back;
    let assets = super::models::asset_root();
    let pad_ui = pad.shows_pad();
    let state = format!("{shown:?} {pad_ui}");
    if card.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = card.root.take() {
        c.entity(root).despawn();
    }
    card.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Gold;
    let back = if pad_ui { pad.name(Gb::East) } else { super::prompt_keys::BACK };
    let turn = if pad_ui { pad.name(Gb::South) } else { super::prompt_keys::OK };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Trainer, "TRAINER CARD", |_| {});
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                justify_content: JustifyContent::Center,
                // The card is as tall as what it holds, as a card is.
                align_items: AlignItems::Start,
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| {
                // RED's picture beside the card, as FireRed's card shows the player.
                if let Some(picture) = picture.clone() {
                    parts::big_disc(body, &kit, Some(picture));
                }
                parts::panel(
                    body,
                    Node { width: px(t::CARD_PANEL_W), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() },
                    |p| {
                        if shown.back {
                            // The back (PrintAllOnCardBack): the name, then the photo's six icons, an empty place where the print has none.
                            if let Some((label, value)) = shown.rows.first() {
                                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                    r.spawn(kit.text(t::ROW_NAME, label.clone(), t::INK_SOFT));
                                    r.spawn(kit.text(t::DETAIL_NUMBER, value.clone(), t::INK));
                                });
                            }
                            let cast = firered_native_prototype::photo::cast(shown.photo_tint);
                            let tint = Color::srgb(cast[0], cast[1], cast[2]);
                            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, padding: UiRect::top(px(t::CARD_ROW_GAP)), ..default() }).with_children(|r| {
                                for kind in shown.photo_kinds {
                                    let picture = (kind != 0).then(|| portraits.of_kind(&server, &super::models::species_key(&session.data, kind)));
                                    parts::box_slot_tinted(r, &kit, picture, false, false, accent, tint);
                                }
                            });
                            return;
                        }
                        for (label, value) in &shown.rows {
                            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                r.spawn(kit.text(t::ROW_NAME, label.clone(), t::INK_SOFT));
                                r.spawn(kit.text(t::DETAIL_NUMBER, value.clone(), t::INK));
                            });
                        }
                        // The eight badges, each over its name: a disc each; one that is won wears FireRed's picture of it (filled in the accent without one).
                        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, padding: UiRect::top(px(t::CARD_ROW_GAP)), ..default() }).with_children(|r| {
                            for (i, won) in shown.badges.iter().enumerate() {
                                r.spawn(Node { width: px(t::BADGE_SLOT_W), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|b| {
                                    let disc = Node { width: px(t::BADGE_DISC), height: px(t::BADGE_DISC), ..default() };
                                    match badge_picture(&assets, i + 1).filter(|_| *won) {
                                        Some(file) => b.spawn((ImageNode::new(server.load(file)), disc)),
                                        None => b.spawn((disc, BackgroundColor(if *won { accent.main() } else { t::TRACK }), BorderRadius::all(px(t::BADGE_DISC / 2.)))),
                                    };
                                    b.spawn(kit.text(t::TYPE_CHIP, short_name(i), t::INK_SOFT));
                                });
                            }
                        });
                    },
                );
            });
            parts::help_line(root, &kit, help(&shown));
            parts::prompt_bar(root, &kit, &[(turn, "TURN OVER"), (back, "BACK")]);
        })
        .id();
    card.root = Some(root);
    card.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_wears_firered_s_picture_when_setup_made_it() {
        let assets = std::env::temp_dir().join(format!("fr3d-badges-{}", std::process::id()));
        std::fs::create_dir_all(assets.join("items/badges")).unwrap();
        std::fs::write(assets.join("items/badges/2.png"), b"png").unwrap();
        assert_eq!(badge_picture(&assets, 2).as_deref(), Some("items/badges/2.png"));
        assert_eq!(badge_picture(&assets, 1), None, "none made: the disc");
        std::fs::remove_dir_all(&assets).unwrap();
    }

    /// The owner's words: the numbers under the badges and a line of names at the bottom do not go together; each badge wears its short name.
    #[test]
    fn each_badge_wears_its_short_name_and_no_line_names_them() {
        assert_eq!((0..8).map(short_name).collect::<Vec<_>>(), ["BOULDER", "CASCADE", "THUNDER", "RAINBOW", "SOUL", "MARSH", "VOLCANO", "EARTH"]);
        let mut all = Shown { badges: [true; 8], ..default() };
        assert_eq!(help(&all), "", "no names line under the card");
        all.badges = [false; 8];
        assert_eq!(help(&all), "No BADGES yet.");
        // Eight names side by side inside the card, at the size they are drawn in.
        let face = ttf_parser::Face::parse(t::POPPINS_BOLD, 0).unwrap();
        for name in (0..8).map(short_name) {
            let wide: f32 = name.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum();
            let wide = wide / f32::from(face.units_per_em()) * t::TYPE_CHIP.size;
            assert!(wide <= t::BADGE_SLOT_W, "{name} is {wide} wide");
        }
        assert!(8. * t::BADGE_SLOT_W <= t::CARD_PANEL_W - 2. * t::PANEL_PAD);
    }

    #[test]
    fn badge_flags_are_firered_s() {
        // FLAG_BADGE01_GET is SYS_FLAGS + 0x20 and FLAG_SYS_POKEMON_GET (set by the quick start) is 0x828,
        // right after the eighth badge.
        assert_eq!(FIRST_BADGE_FLAG + 8, 0x828);
        assert_eq!(BADGES.len(), 8);
    }
}
