//! The level-up window of a battle (0.16.0, B5's second half): after "grew to LV. N!" FireRed's Cmd_drawlvlupbox
//! (battle_script_commands.c 5665-5750) draws a window of six rows on the right of the screen: first each stat's gain ("MAX. HP + 2"),
//! then, after a press, each stat's new value; a second press closes it. The rows and their order are show.rs (level_up_gains,
//! level_up_new_stats); the director holds the beat and the page (battle_director.rs `Beat::LevelUp`); this draws what it holds.
use super::battle_director::Director;
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Fonts};
use bevy::prelude::*;

/// Wide enough for "SP. ATK" and a number, as FireRed's window of 12 tiles.
const WIDTH: f32 = 300.;

/// The window on screen and the rows it was drawn with.
#[derive(Default)]
pub(super) struct Drawn {
    root: Option<Entity>,
    rows: Option<Vec<(&'static str, String)>>,
}

/// Draws the window while the director holds a level-up beat; it is drawn again only when its rows change.
pub(super) fn draw(mut c: Commands, director: Res<Director>, fonts: Option<Res<Fonts>>, icons: Option<Res<Icons>>, mut drawn: Local<Drawn>) {
    let rows = director.player.level_up_rows();
    if drawn.rows == rows {
        return;
    }
    if let Some(root) = drawn.root.take() {
        c.entity(root).despawn();
    }
    drawn.rows = rows.clone();
    let (Some(rows), Some(fonts), Some(icons)) = (rows, fonts, icons) else { return };
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, right: px(t::MARGIN), top: percent(14.), width: px(WIDTH), ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::panel(root, Node { width: percent(100.), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::CARD_ROW_GAP), ..default() }, |p| {
                for (name, value) in &rows {
                    p.spawn(Node { width: percent(100.), justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|row| {
                        row.spawn(kit.text(t::BODY, *name, t::INK));
                        row.spawn(kit.text(t::BODY, value.clone(), t::INK));
                    });
                }
            });
        })
        .id();
    drawn.root = Some(root);
}
