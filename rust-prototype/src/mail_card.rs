//! A MAIL's card with its message (mail.c ReadMail with `messageExists`): FireRed's own picture of the card over the whole screen (the 240 x 160
//! picture made from the player's own file, `bag_screen::mail_card`), the writer's name ("From NAME") in the name window and the nine words in
//! rows of two, two, two, two and one in the message window (`mail::card_lines`), until A or B. It is shown for a mail the party menu's MAIL
//! menu READs (`Team::read_mail`) and for a mail of the PC's MAILBOX (`Field::mail_read_request`); the card of an item read in the BAG has no message
//! and is the BAG's own (`bag_screen::Mode::Mail`).
//!
//! The places are mail.c's: the message window is at tile (3, 4), its text at (messageLeft 8, y + messageTop 3) with 16 pixels a line; the name window
//! is at tile (15, 15) with the name at (nameX, nameY) by the mail (sMessageLayouts_5x2); the text colour is the card's (sGfxHeaders textpals).
use super::ui_tokens::{self as t, Fonts, Type};
use super::{bag_screen, field_screen, persistence, team_screen};
use bevy::prelude::*;
use firered_native_prototype::easy_chat::EasyChat;
use firered_native_prototype::mail::{self, Mail};

/// What is up: the item the card is of and the mail it shows, and whether the MAILBOX asked for it (it is answered when the card is closed).
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    mail: Mail,
    from_pc: bool,
}

#[derive(Resource, Default)]
pub(super) struct MailCard {
    shown: Option<Shown>,
    root: Option<Entity>,
    drawn: Option<(Shown, u32)>,
}

impl MailCard {
    /// A card is up: the screen under it has no keys.
    pub(super) fn open(&self) -> bool {
        self.shown.is_some()
    }
}

/// sMessageLayouts_5x2: where the writer's name goes on each card (nameX, nameY), in order of the items ORANGE to RETRO; the message is at (8, 3) on all.
const NAMES: [(f32, f32); 12] = [(8., 0.), (14., 3.), (16., 0.), (14., 0.), (12., 3.), (18., 0.), (20., 0.), (20., 6.), (16., 0.), (14., 0.), (16., 8.), (16., 0.)];
/// sGfxHeaders textpals[0]: white text on the cards that are dark (HARBOR, MECH, WOOD, BEAD, SHADOW), dark on the others.
const WHITE_TEXT: [bool; 12] = [false, true, false, true, true, false, true, true, false, false, false, false];

/// The card of the item (`ITEM_TO_MAIL`, ORANGE first) as a number 0 to 11, from its name in the table.
fn kind_of(data: &firered_native_prototype::core::Data, item: u16) -> usize {
    const ORDER: [&str; 12] = ["ORANGE", "HARBOR", "GLITTER", "MECH", "WOOD", "WAVE", "BEAD", "SHADOW", "TROPIC", "DREAM", "FAB", "RETRO"];
    let name = data.items.get(&item).and_then(|i| i.fields.get("english")).and_then(serde_json::Value::as_str).unwrap_or("");
    ORDER.iter().position(|w| name.strip_suffix(" MAIL") == Some(*w)).unwrap_or(0)
}

/// Opens a card asked for, and closes it on A or B (ShowMailCB_WaitButton), answering whoever asked.
pub(super) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mut card: ResMut<MailCard>,
    mut field: ResMut<field_screen::Field>,
    mut team: ResMut<team_screen::Team>,
    session: Res<persistence::Session>,
) {
    if let Some(shown) = &card.shown {
        let a = [KeyCode::Space, KeyCode::Enter, KeyCode::KeyZ, KeyCode::Escape, KeyCode::Backspace, KeyCode::ShiftLeft, KeyCode::KeyX];
        if a.iter().any(|k| keys.just_pressed(*k)) {
            if shown.from_pc {
                field.mail_read_done = true;
            }
            team.read_mail = None;
            card.shown = None;
        }
        return;
    }
    if let Some(slot) = team.read_mail {
        // CB2_ReadHeldMail: the mail the Pokemon in that slot holds.
        let mail = session.state.party.get(slot).and_then(|m| m.mail).map(|id| mail::at(&session.state, usize::from(id)));
        match mail {
            Some(mail) => card.shown = Some(Shown { mail, from_pc: false }),
            None => team.read_mail = None,
        }
    } else if let Some(mail) = field.mail_read_request.take() {
        card.shown = Some(Shown { mail, from_pc: true });
    }
}

/// The card over the screen, redrawn when what is up (or the window's height) changes.
pub(super) fn draw(
    mut c: Commands,
    mut card: ResMut<MailCard>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    server: Res<AssetServer>,
    windows: Query<&Window>,
) {
    let card = &mut *card;
    let Some(shown) = card.shown.clone() else {
        if let Some(root) = card.root.take() {
            c.entity(root).despawn();
        }
        card.drawn = None;
        return;
    };
    let Some(fonts) = fonts else { return };
    let height = windows.iter().next().map_or(720., |w| w.height());
    let key = (shown.clone(), height as u32);
    if card.drawn.as_ref() == Some(&key) {
        return;
    }
    if let Some(root) = card.root.take() {
        c.entity(root).despawn();
    }
    let data = &session.data;
    let kind = kind_of(data, shown.mail.item_id);
    let file = bag_screen::mail_card(data, shown.mail.item_id).filter(|f| super::models::asset_root().join(f).exists());
    // One GBA pixel on this screen: the card is 240 x 160 and fills the window's height.
    let unit = height / 160.;
    let ink = if WHITE_TEXT[kind] { Color::WHITE } else { Color::srgb(0.32, 0.32, 0.32) };
    let font = fonts.font(Type { bold: false, size: (unit * 12.).max(8.) });
    let table = EasyChat::source();
    let lines = mail::card_lines(&table, &shown.mail.words);
    let at = |x: f32, y: f32| Node { position_type: PositionType::Absolute, left: px(x * unit), top: px(y * unit), ..default() };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(t::MENU_Z + 2),
        ))
        .with_children(|root| {
            root.spawn(Node { height: percent(100.), aspect_ratio: Some(1.5), position_type: PositionType::Relative, ..default() }).with_children(|card| {
                if let Some(file) = file {
                    card.spawn((ImageNode::new(server.load(file)), Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() }));
                }
                // The message window (3, 4 tiles), a line each 16 pixels, an empty line takes no room (AddMailMessagePrinters).
                for (i, line) in lines.iter().enumerate() {
                    card.spawn((Text::new(line.clone()), font.clone(), TextColor(ink), at(3. * 8. + 8., 4. * 8. + 3. + 16. * i as f32)));
                }
                // The name window (15, 15 tiles): "From NAME".
                let (nx, ny) = NAMES[kind];
                card.spawn((Text::new(mail::from_line(&shown.mail)), font.clone(), TextColor(ink), at(15. * 8. + nx, 15. * 8. + ny)));
            });
        })
        .id();
    card.root = Some(root);
    card.drawn = Some(key);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every one of the twelve cards has its place for the name and its text colour, in FireRed's order.
    #[test]
    fn the_twelve_cards_have_their_places() {
        let data = firered_native_prototype::core::Data::source();
        let kinds: Vec<usize> = ["ORANGE", "HARBOR", "GLITTER", "MECH", "WOOD", "WAVE", "BEAD", "SHADOW", "TROPIC", "DREAM", "FAB", "RETRO"]
            .iter()
            .map(|w| kind_of(&data, data.ids[&format!("ITEM_{w}_MAIL")]))
            .collect();
        assert_eq!(kinds, (0..12).collect::<Vec<_>>());
        assert_eq!((NAMES[7], WHITE_TEXT[7], WHITE_TEXT[0]), ((20., 6.), true, false));
    }
}
