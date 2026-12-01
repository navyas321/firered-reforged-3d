//! The Trainer Card (menu look step L5, BL-2980; designs BL-2961 section 5, BL-2871 5.3): the start menu's
//! RED entry. A gold header and one wide panel styled as a card with FireRed's labels (trainer_card.c):
//! NAME, IDNo., MONEY, POKéDEX (the number caught), TIME, and the eight badges as discs that fill in once
//! won (FLAG_BADGE01_GET to FLAG_BADGE08_GET). A or B closes it and the menu comes back. The date the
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

/// What the card shows, as label and value, and the badges won.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub rows: Vec<(String, String)>,
    pub badges: [bool; 8],
    /// RED's picture is drawn beside the facts (BL-3025 point 4); without his model the card has none.
    pub picture: bool,
}

#[derive(Resource, Default)]
pub(super) struct TrainerCard {
    pub open: bool,
    pub just_closed: bool,
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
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
    Shown {
        rows: vec![
            ("NAME".into(), st.player_name().into()),
            ("IDNo.".into(), format!("{:05}", st.trainer_id & 0xFFFF)),
            ("MONEY".into(), format!("${}", super::start_menu::group_thousands(st.money))),
            ("POKéDEX".into(), st.pokedex.count(true, st.national_pokedex_enabled()).to_string()),
            ("TIME".into(), super::start_menu::play_clock(st.play_seconds)),
        ],
        badges,
        picture: false,
    }
}

/// A or B (Space, Enter, Shift, Backspace, Esc) closes the card.
pub(super) fn controls(mut card: ResMut<TrainerCard>, keys: Res<ButtonInput<KeyCode>>, mut hand: ResMut<super::hand_back::HandBack>) {
    card.just_closed = false;
    if !card.open || hand.keys_used() {
        return;
    }
    if [KeyCode::Space, KeyCode::Enter, KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape].iter().any(|k| keys.just_pressed(*k)) {
        card.open = false;
        card.just_closed = true;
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
                        for (label, value) in &shown.rows {
                            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                r.spawn(kit.text(t::ROW_NAME, label.clone(), t::INK_SOFT));
                                r.spawn(kit.text(t::DETAIL_NUMBER, value.clone(), t::INK));
                            });
                        }
                        // The eight badges: a disc each, filled in the accent once won.
                        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, padding: UiRect::top(px(t::CARD_ROW_GAP)), ..default() }).with_children(|r| {
                            for (i, won) in shown.badges.iter().enumerate() {
                                r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(t::CARD_ROW_GAP), ..default() }).with_children(|b| {
                                    b.spawn((
                                        Node { width: px(t::BADGE_DISC), height: px(t::BADGE_DISC), ..default() },
                                        BackgroundColor(if *won { accent.main() } else { t::TRACK }),
                                        BorderRadius::all(px(t::BADGE_DISC / 2.)),
                                    ));
                                    b.spawn(kit.text(t::SMALL_CHIP, (i + 1).to_string(), t::INK_SOFT));
                                });
                            }
                        });
                    },
                );
            });
            let won: Vec<&str> = BADGES.iter().zip(shown.badges).filter(|(_, w)| *w).map(|(n, _)| *n).collect();
            parts::help_line(root, &kit, &if won.is_empty() { "No BADGES yet.".to_string() } else { won.join(", ") });
            parts::prompt_bar(root, &kit, &[(back, "BACK")]);
        })
        .id();
    card.root = Some(root);
    card.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_flags_are_firered_s() {
        // FLAG_BADGE01_GET is SYS_FLAGS + 0x20 and FLAG_SYS_POKEMON_GET (set by the quick start) is 0x828,
        // right after the eighth badge.
        assert_eq!(FIRST_BADGE_FLAG + 8, 0x828);
        assert_eq!(BADGES.len(), 8);
    }
}
