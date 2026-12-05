//! The party balls of a trainer battle (the owner, 0.17.0: "trainer battles don't show the number of pokeballs indicating how many pkmn
//! they have and also greyed out when they faint like in firered / lets go").
//!
//! FireRed's party summary (battle_interface.c CreatePartyStatusSummarySprites, 1080-1230): one ball per party slot, six slots; a slot with
//! no Pokemon is an empty ball (tile +1), a Pokemon with a status condition has its own (+2), a fainted one a grey one (+3). Both sides show
//! them in a trainer battle (the player's from the left of the bar, the trainer's mirrored). Here: a row of six dots on each side's card,
//! in the party's own order, redrawn from the live battle each frame, so a faint greys its dot the moment the Pokemon faints and a send-out
//! shows the next one. A wild battle shows none (FireRed's wild battle has no trainer's bar).

use bevy::prelude::*;

use super::{battle_screen, field_screen::Field, persistence::Session};

/// FireRed's party size: the slots of the summary.
pub const SLOTS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ball {
    /// A Pokemon that can fight.
    Healthy,
    /// A Pokemon with a status condition (tile +2).
    Status,
    /// A fainted Pokemon: grey (tile +3).
    Fainted,
    /// No Pokemon in the slot (tile +1).
    Empty,
}

/// One slot's ball from its Pokemon's HP and status (the rule every slot goes through).
pub fn ball_of(hp: u16, status: u32) -> Ball {
    if hp == 0 {
        Ball::Fainted
    } else if status != 0 {
        Ball::Status
    } else {
        Ball::Healthy
    }
}

/// The player's six slots: the party in its order, the rest empty.
pub fn player_balls(party: &[(u16, u32)]) -> [Ball; SLOTS] {
    let mut out = [Ball::Empty; SLOTS];
    for (slot, (hp, status)) in party.iter().take(SLOTS).enumerate() {
        out[slot] = ball_of(*hp, *status);
    }
    out
}

/// The trainer's six slots in the trainer's party order: the one in battle (`active`: its index, HP and status), the ones still to come
/// (`bench`: index, HP, status), the fainted ones (`fainted`: indexes), and nothing beyond the party's `len`.
pub fn foe_balls(len: usize, active: (usize, u16, u32), bench: &[(usize, u16, u32)], fainted: &[usize]) -> [Ball; SLOTS] {
    let mut out = [Ball::Empty; SLOTS];
    for (slot, ball) in out.iter_mut().enumerate().take(len.min(SLOTS)) {
        *ball = if slot == active.0 {
            ball_of(active.1, active.2)
        } else if let Some((_, hp, status)) = bench.iter().find(|(i, ..)| *i == slot) {
            ball_of(*hp, *status)
        } else if fainted.contains(&slot) {
            Ball::Fainted
        } else {
            Ball::Empty
        };
    }
    out
}

fn colour(b: Ball) -> (Color, Color) {
    // (fill, edge): FireRed's balls are red and white; a status ball is tinted; a fainted one is grey; an empty slot is a hollow ring.
    match b {
        Ball::Healthy => (Color::srgb(0.90, 0.26, 0.22), Color::srgb(0.98, 0.98, 0.98)),
        Ball::Status => (Color::srgb(0.96, 0.62, 0.16), Color::srgb(0.98, 0.98, 0.98)),
        Ball::Fainted => (Color::srgb(0.58, 0.60, 0.65), Color::srgb(0.82, 0.83, 0.86)),
        Ball::Empty => (Color::NONE, Color::srgb(0.70, 0.72, 0.77)),
    }
}

/// A side's tray of six dots, a child of that side's first card.
#[derive(Component)]
pub struct Tray(pub usize);

/// One dot of a tray.
#[derive(Component)]
pub struct Dot(pub usize, pub usize);

const DOT: f32 = 14.;

/// Spawns each side's tray once, and each frame shows the trays in a trainer battle only and colours every dot from the live battle.
pub fn draw(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    field: Res<Field>,
    session: Res<Session>,
    cards: Query<(Entity, &battle_screen::CardPart)>,
    mut trays: Query<(&Tray, &mut Node)>,
    mut dots: Query<(&Dot, &mut BackgroundColor, &mut BorderColor)>,
    mut shown: Local<[Option<[Ball; SLOTS]>; 2]>,
) {
    if trays.iter().next().is_none() {
        for side in 0..2usize {
            let Some((card, _)) = cards.iter().find(|(_, p)| **p == battle_screen::CardPart::Card(side)) else { continue };
            c.entity(card).with_children(|card| {
                card.spawn((
                    Tray(side),
                    Node {
                        position_type: PositionType::Absolute,
                        top: percent(100.),
                        // The player's tray under the left end of its card, the trainer's under the right end.
                        left: if side == 0 { px(10.) } else { Val::Auto },
                        right: if side == 1 { px(10.) } else { Val::Auto },
                        margin: UiRect::top(px(6.)),
                        padding: UiRect::axes(px(10.), px(5.)),
                        column_gap: px(5.),
                        align_items: AlignItems::Center,
                        display: Display::None,
                        ..default()
                    },
                    BackgroundColor(super::ui_tokens::BATTLE_CARD_FILL.with_alpha(0.85)),
                    BorderRadius::all(px(DOT)),
                ))
                .with_children(|tray| {
                    for slot in 0..SLOTS {
                        tray.spawn((
                            Dot(side, slot),
                            Node { width: px(DOT), height: px(DOT), border: UiRect::all(px(2.)), ..default() },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(Color::NONE),
                            BorderRadius::all(px(DOT / 2.)),
                        ));
                    }
                });
            });
        }
        return;
    }
    let trainer = screen.active && screen.integrated && !screen.battle.is_wild && field.foe_party_len() > 0;
    let want = if trainer {
        let own = {
            let mut party: Vec<(u16, u32)> = session.state.party.iter().map(|m| (m.hp, m.status)).collect();
            // The one in battle: its live HP (the party's is written back when the battle ends).
            if let (Some(slot), Some(mon)) = (party.get_mut(screen.party_slot), screen.battle.mons.first()) {
                *slot = (mon.hp, mon.status);
            }
            player_balls(&party)
        };
        let foe = screen.battle.mons.get(1).map(|m| field.foe_balls(m.hp, m.status));
        [Some(own), foe]
    } else {
        [None, None]
    };
    for (tray, mut node) in &mut trays {
        let display = if want[tray.0].is_some() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    if *shown == want {
        return;
    }
    *shown = want;
    for (Dot(side, slot), mut fill, mut edge) in &mut dots {
        let Some(balls) = want[*side] else { continue };
        let (f, e) = colour(balls[*slot]);
        fill.0 = f;
        *edge = BorderColor::all(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trainer with 3 Pokemon shows 3 balls (and three empty slots); when the one in battle faints, one ball is grey and two are not; the
    /// next one comes in and the grey one stays in its place.
    #[test]
    fn a_trainer_of_three_shows_three_balls_and_a_faint_greys_one() {
        let shown = |balls: [Ball; SLOTS]| balls.iter().filter(|b| **b != Ball::Empty).count();
        // Opening: the first in battle, two to come.
        let opening = foe_balls(3, (0, 20, 0), &[(1, 18, 0), (2, 15, 0)], &[]);
        assert_eq!(shown(opening), 3);
        assert_eq!(opening, [Ball::Healthy, Ball::Healthy, Ball::Healthy, Ball::Empty, Ball::Empty, Ball::Empty]);
        // The first faints (its HP is 0 while it is still the one in battle).
        let fainted = foe_balls(3, (0, 0, 0), &[(1, 18, 0), (2, 15, 0)], &[]);
        assert_eq!(fainted.iter().filter(|b| **b == Ball::Fainted).count(), 1);
        assert_eq!(fainted.iter().filter(|b| **b == Ball::Healthy).count(), 2);
        // The second is sent out: the first is in the fainted list, still in its place.
        let next = foe_balls(3, (1, 18, 0), &[(2, 15, 0)], &[0]);
        assert_eq!(next, [Ball::Fainted, Ball::Healthy, Ball::Healthy, Ball::Empty, Ball::Empty, Ball::Empty]);
        // A status condition has its own ball; the player's slots are the party's own order.
        assert_eq!(player_balls(&[(30, 0), (0, 0), (12, 1)]), [Ball::Healthy, Ball::Fainted, Ball::Status, Ball::Empty, Ball::Empty, Ball::Empty]);
    }
}
