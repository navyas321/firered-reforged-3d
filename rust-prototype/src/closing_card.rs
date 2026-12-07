//! D-570(2): the closing card of the end credits. After the credits' last page (the game's own words, `DoCredits`) the screen goes
//! to a night sky with the game's name in FireRed's fire colours and nothing else (no names): FIRERED over a flame line over
//! REFORGED 3D, a warm glow behind it, lifting out of black. It stays at least `HOLD` seconds, then the next press goes on to the
//! player's own door in Pallet Town (the credits' end warp).
use bevy::prelude::*;

use super::{field_screen::Field, ui_tokens as t};

/// The least time the card stays before a press lets it go (s).
pub const HOLD: f32 = 2.5;
/// The time the card takes to lift out of black (s).
pub const LIFT: f32 = 1.2;

/// Whether the card has been shown long enough and the player pressed on.
pub fn done(seconds: f32, pressed: bool) -> bool {
    seconds >= HOLD && pressed
}

/// How much of the black is left `seconds` after the card began (1 at the start, 0 once it has lifted).
pub fn black(seconds: f32) -> f32 {
    (1. - seconds / LIFT).clamp(0., 1.)
}

#[derive(Component)]
pub(super) struct Card;
#[derive(Component)]
pub(super) struct Black;

pub(super) fn draw(
    mut c: Commands,
    field: Res<Field>,
    fonts: Option<Res<t::Fonts>>,
    cards: Query<Entity, With<Card>>,
    mut blacks: Query<&mut BackgroundColor, With<Black>>,
) {
    let Some(seconds) = field.card() else {
        for e in &cards {
            c.entity(e).despawn();
        }
        return;
    };
    for mut b in &mut blacks {
        b.0 = Color::srgba(0., 0., 0., black(seconds));
    }
    let Some(fonts) = fonts else { return };
    if !cards.is_empty() {
        return;
    }
    let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
    let centre = Node { width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(14.), ..default() };
    c.spawn((Card, full.clone(), GlobalZIndex(t::MENU_Z + 50), BackgroundGradient::from(LinearGradient::new(std::f32::consts::PI, vec![ColorStop::new(t::CLOSING_TOP, percent(0.)), ColorStop::new(t::CLOSING_BOTTOM, percent(100.))]))))
        .with_children(|p| {
            // The glow behind the name.
            p.spawn((
                Node { position_type: PositionType::Absolute, left: percent(50.), top: percent(50.), margin: UiRect { left: px(-420.), top: px(-260.), ..default() }, width: px(840.), height: px(520.), ..default() },
                BackgroundGradient::from(RadialGradient::new(UiPosition::CENTER, RadialGradientShape::ClosestSide, vec![ColorStop::new(t::CLOSING_GLOW, percent(0.)), ColorStop::new(t::CLOSING_GLOW_EDGE, percent(100.))])),
            ));
            p.spawn(centre).with_children(|p| {
                p.spawn((Text::new("FIRERED"), fonts.font(t::CLOSING_NAME), TextColor(t::FLAME_2), TextShadow { offset: Vec2::new(0., 7.), color: t::FLAME_DARK }));
                p.spawn((
                    Node { width: px(t::CLOSING_LINE_W), height: px(t::CLOSING_LINE_H), ..default() },
                    BorderRadius::all(px(t::CLOSING_LINE_H / 2.)),
                    BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::new(t::CLOSING_GLOW_EDGE, percent(0.)), ColorStop::new(t::FLAME, percent(30.)), ColorStop::new(t::PAPER, percent(50.)), ColorStop::new(t::FLAME, percent(70.)), ColorStop::new(t::CLOSING_GLOW_EDGE, percent(100.))])),
                ));
                p.spawn((Text::new("R E F O R G E D   3 D"), fonts.font(t::CLOSING_SUB), TextColor(t::PAPER)));
            });
            // The black it lifts out of.
            p.spawn((Black, full, BackgroundColor(Color::BLACK)));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card holds for its time before a press lets it go, and lifts out of black over its first moments.
    #[test]
    fn the_card_holds_then_a_press_lets_it_go() {
        assert!(!done(0.5, true) && !done(HOLD, false) && done(HOLD, true));
        assert_eq!((black(0.), black(LIFT), black(10.)), (1., 0., 0.));
    }
}
