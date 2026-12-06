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

/// The gap between the window's foot and the text box's top.
const GAP: f32 = 12.;
/// The window's six rows and their padding, in pixels.
fn height() -> f32 {
    6. * t::BODY.size * t::DIALOGUE_LINE + 5. * t::CARD_ROW_GAP + 2. * t::PANEL_PAD
}
/// Where the window's foot stands above the screen's bottom edge: over the battle's text box (two lines, the box the level-up's
/// "grew to LV. N!" is in), which stands over the command bar's room and the stage's bottom padding (battle_stage::hud_style). Lower
/// right, so it never reaches either HP box, which stand at the top (the owner, 0.17.0: it covered the foe's HP bar). `lift` is what
/// the box has grown past its two lines (a third line eases in), so the window rises with the box and never stands in it.
fn bottom(lift: f32) -> f32 {
    lift + t::BATTLE_STAGE_BOTTOM + t::BATTLE_BAR_H + t::BATTLE_STAGE_GAP + 2. * t::BATTLE_TEXT_PAD.1 + 2. * t::BATTLE_LINE.size * t::DIALOGUE_LINE + GAP
}

/// The window on screen and the rows it was drawn with.
#[derive(Default)]
pub(super) struct Drawn {
    root: Option<Entity>,
    rows: Option<Vec<(&'static str, String)>>,
}

/// Draws the window while the director holds a level-up beat; it is drawn again only when its rows change.
pub(super) fn draw(
    mut c: Commands,
    director: Res<Director>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    mut drawn: Local<Drawn>,
    log_box: Query<&Node, With<super::battle_screen::LogBox>>,
    mut nodes: Query<&mut Node, Without<super::battle_screen::LogBox>>,
) {
    let lift = log_box.single().ok().and_then(|n| if let Val::Px(h) = n.height { Some((h - super::battle_screen::log_box_height(2)).max(0.)) } else { None }).unwrap_or(0.);
    if let Some(root) = drawn.root {
        if let Ok(mut node) = nodes.get_mut(root) {
            let want = px(bottom(lift));
            if node.bottom != want {
                node.bottom = want;
            }
        }
    }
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
            Node { position_type: PositionType::Absolute, right: px(t::MARGIN), bottom: px(bottom(lift)), width: px(WIDTH), ..default() },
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner's 0.17.0 photo: the window covered the foe's HP bar. At 16:9 and 16:10 windows, over a single battle's stage cards and a
    /// double battle's stacks, the window's top is under both columns of cards, and its foot is above the text box.
    #[test]
    fn the_level_up_window_never_overlaps_an_hp_box() {
        // The window is on the right, under the foe's cards: a single battle's one (a name line and the bar) or a double battle's two stacked.
        let [_, foe] = super::super::battle_screen::stage_stack_heights();
        let g = super::super::battle_screen::card_geometry(true, false);
        let tallest = foe.max(t::BATTLE_BADGE_LINE + 12. + 12. + 2. * g.pad);
        // The cards stand 20 px below the screen's top (the panel's padding).
        for (w, h) in [(1280., 720.), (1280., 800.), (1920., 1080.), (1920., 1200.)] {
            let top = h - bottom(0.) - height();
            assert!(top >= 20. + tallest, "{w}x{h}: the window's top {top} is under the cards' bottom {}", 20. + tallest);
        }
    }
}
