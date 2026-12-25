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

/// The ball of the Pokemon in battle, as the director has shown it so far: grey only once the faint has been played (`gone`: the faint beat),
/// never because the battle's own HP is already 0 while the finishing move's look and the bar's run down are still on the screen.
pub fn active_ball(shown_hp: u16, status: u32, gone: bool) -> Ball {
    if gone {
        Ball::Fainted
    } else {
        ball_of(shown_hp.max(1), status)
    }
}

/// A ball's parts: (top half, bottom half, band, button, edge), in the colours of FireRed's own party-summary ball tiles (battle_interface.c
/// B_INTERFACE_GFX_BALL_PARTY_SUMMARY: four tiles of healthbox_elements.png under healthbar.pal): the normal one is red-orange over cream with a
/// grey band, a status one is a solid dark green-grey disc (tile +2), a fainted one grey over cream with a dark band (tile +3), an empty slot a
/// hollow ring (tile +1); every one has the dark violet outline.
fn parts(b: Ball) -> [Color; 5] {
    let ink = Color::srgb(0.29, 0.25, 0.35);
    let dark = Color::srgb(0.32, 0.42, 0.35);
    let grey = Color::srgb(0.51, 0.51, 0.55);
    let cream = Color::srgb(0.84, 0.80, 0.74);
    match b {
        Ball::Healthy => [Color::srgb(0.92, 0.46, 0.30), cream, grey, Color::srgb(1., 1., 1.), ink],
        Ball::Status => [dark, dark, dark, dark, ink],
        Ball::Fainted => [grey, cream, dark, cream, ink],
        // The hollow ball (tile +1) has the dark band across the middle, broken by the button's ring: the band and the ring are the ink.
        Ball::Empty => [Color::NONE, Color::NONE, ink, Color::NONE, ink],
    }
}

/// A side's tray of six dots, a child of that side's first card.
#[derive(Component)]
pub struct Tray(pub usize);

/// One ball of a tray (side, slot), and its parts: 0 the top half, 1 the bottom half, 2 the band, 3 the button.
#[derive(Component)]
pub struct Dot(pub usize, pub usize);
#[derive(Component)]
pub struct BallPart(pub usize, pub usize, pub usize);

const DOT: f32 = 18.;

/// The rows a trainer battle shows: both sides', at every moment of the battle (the opening, a turn of moves, a faint, a send-out).
pub fn rows(trainer: bool, own: Option<[Ball; SLOTS]>, foe: Option<[Ball; SLOTS]>) -> [Option<[Ball; SLOTS]>; 2] {
    if trainer { [own, foe] } else { [None, None] }
}

/// A side's row as far as the opening has got (Let's Go's order, seen in its frames): None: no row yet; Some(n): the first n slots show
/// their balls, the rest are hollow rings. Both rows are whole for the rest of the battle (D-575).
pub(super) fn row_state(side: usize, player: &super::battle_director::Player) -> Option<usize> {
    player.row(side)
}

/// `balls` with the first `n` slots put in.
pub fn filled(balls: [Ball; SLOTS], n: usize) -> [Ball; SLOTS] {
    std::array::from_fn(|i| if i < n { balls[i] } else { Ball::Empty })
}

/// A side's ball row as a node: it hangs under its card (absolute, `top: 100%`), the player's under the left end, the trainer's under the right
/// end, so it takes no room in the card and both sides' cards stand on one line with or without it (the owner's find, 0.17.3).
pub fn tray_node(side: usize) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: percent(100.),
        left: if side == 0 { px(10.) } else { Val::Auto },
        right: if side == 1 { px(10.) } else { Val::Auto },
        margin: UiRect::top(px(6.)),
        padding: UiRect::axes(px(10.), px(5.)),
        column_gap: px(5.),
        align_items: AlignItems::Center,
        display: Display::None,
        ..default()
    }
}

/// The two sides' rows as they are now, from the live battle: what `draw` paints (and what the story proof reads of it).
pub(super) fn live(screen: &battle_screen::Screen, field: &Field, session: &Session, director: Option<&super::battle_director::Director>) -> [Option<[Ball; SLOTS]>; 2] {
    let trainer = screen.active && screen.integrated && !screen.battle.is_wild && field.foe_party_len() > 0;
    if trainer {
        let own = {
            let mut party: Vec<(u16, u32)> = session.state.party.iter().map(|m| (m.hp, m.status)).collect();
            // The one in battle: its live HP (the party's is written back when the battle ends).
            if let (Some(slot), Some(mon)) = (party.get_mut(screen.party_slot), screen.battle.mons.first()) {
                *slot = (mon.hp, mon.status);
            }
            let mut balls = player_balls(&party);
            // The one in battle greys with the faint the director plays, not with the battle's own HP (which is 0 while the move still plays).
            if let (Some(ball), Some((shown, gone))) = (balls.get_mut(screen.party_slot), director.and_then(|d| d.player.box_of(0).filter(|_| d.directing()).map(|b| (b, d.player.gone[0])))) {
                *ball = active_ball(shown.hp, shown.status, gone);
            }
            balls
        };
        let foe = screen.battle.mons.get(1).map(|m| {
            let mut balls = field.foe_balls(m.hp, m.status);
            if let (Some(ball), Some((shown, gone))) = (balls.get_mut(field.foe_active_index()), director.and_then(|d| d.player.box_of(1).filter(|_| d.directing()).map(|b| (b, d.player.gone[1])))) {
                *ball = active_ball(shown.hp, shown.status, gone);
            }
            balls
        });
        // D-575: in a trainer battle both rows stay up for the whole battle (the owner's find of 2026-12-07: they vanished after the opening).
        let put = |side: usize, balls: [Ball; SLOTS]| match director.filter(|d| d.directing()) {
            Some(d) => row_state(side, &d.player).map(|n| filled(balls, n)),
            None => Some(balls),
        };
        let [own, foe] = rows(true, Some(own), foe);
        [own.and_then(|b| put(0, b)), foe.and_then(|b| put(1, b))]
    } else {
        [None, None]
    }
}

/// What a side's row of balls hangs from: its half of the card row, not the card, which slides away when its Pokemon faints.
pub fn tray_home(side: usize) -> battle_screen::CardPart {
    battle_screen::CardPart::Half(side)
}

/// Spawns each side's tray once, and each frame shows the trays in a trainer battle only and colours every dot from the live battle.
pub fn draw(
    mut c: Commands,
    screen: Res<battle_screen::Screen>,
    field: Res<Field>,
    session: Res<Session>,
    director: Res<super::battle_director::Director>,
    cards: Query<(Entity, &battle_screen::CardPart)>,
    mut trays: Query<(&Tray, &mut Node)>,
    mut dots: Query<(&Dot, &mut BorderColor), Without<BallPart>>,
    mut paints: Query<(&BallPart, &mut BackgroundColor, Option<&mut BorderColor>), Without<Dot>>,
    mut shown: Local<[Option<[Ball; SLOTS]>; 2]>,
) {
    // Each side's tray is made once, when that side's half exists (one may be there a frame before the other: a side whose tray was left
    // for later would show no row for the whole battle).
    let have: Vec<usize> = trays.iter().map(|(t, _)| t.0).collect();
    if have.len() < 2 {
        for side in (0..2usize).filter(|side| !have.contains(side)) {
            let Some((card, _)) = cards.iter().find(|(_, p)| **p == tray_home(side)) else { continue };
            c.entity(card).with_children(|card| {
                card.spawn((
                    Tray(side),
                    Visibility::Visible,
                    tray_node(side),
                    BackgroundColor(super::ui_tokens::BATTLE_CARD_FILL.with_alpha(0.85)),
                    BorderRadius::all(px(DOT)),
                ))
                .with_children(|tray| {
                    for slot in 0..SLOTS {
                        // A small Poke Ball: red top, white bottom, the band across and the button in the middle.
                        // Each half is a half disc (rounded on its outer corners to the ball's inner radius): the clip of a rounded box is a rectangle's,
                        // so a square half poked its corners past the outline.
                        let inner = px((DOT - 3.) / 2.);
                        let half = |part: usize, top: bool| {
                            (
                                BallPart(side, slot, part),
                                Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), top: if top { px(0.) } else { percent(50.) }, height: percent(50.), ..default() },
                                BackgroundColor(Color::NONE),
                                if top { BorderRadius::top(inner) } else { BorderRadius::bottom(inner) },
                            )
                        };
                        tray.spawn((
                            Dot(side, slot),
                            Node { width: px(DOT), height: px(DOT), border: UiRect::all(px(1.5)), overflow: Overflow::clip(), ..default() },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(Color::NONE),
                            BorderRadius::all(px(DOT / 2.)),
                        ))
                        .with_children(|ball| {
                            ball.spawn(half(0, true));
                            ball.spawn(half(1, false));
                            ball.spawn((
                                BallPart(side, slot, 2),
                                Node { position_type: PositionType::Absolute, left: px(0.), right: px(0.), top: px(DOT / 2. - 2.), height: px(2.), ..default() },
                                BackgroundColor(Color::NONE),
                            ));
                            ball.spawn((
                                BallPart(side, slot, 3),
                                Node { position_type: PositionType::Absolute, left: px(DOT / 2. - 4.5), top: px(DOT / 2. - 4.5), width: px(6.), height: px(6.), border: UiRect::all(px(1.5)), ..default() },
                                BackgroundColor(Color::NONE),
                                BorderColor::all(Color::NONE),
                                BorderRadius::all(px(4.)),
                            ));
                        });
                    }
                });
            });
        }
        return;
    }
    let want = live(&screen, &field, &session, Some(&director));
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
    for (Dot(side, slot), mut edge) in &mut dots {
        let Some(balls) = want[*side] else { continue };
        *edge = BorderColor::all(parts(balls[*slot])[4]);
    }
    for (BallPart(side, slot, part), mut fill, edge) in &mut paints {
        let Some(balls) = want[*side] else { continue };
        let colours = parts(balls[*slot]);
        fill.0 = if *part == 3 { colours[3] } else { colours[*part] };
        if let Some(mut edge) = edge {
            *edge = BorderColor::all(colours[4]);
        }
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

    /// The owner's find of 2026-12-07 ("The empty pokeballs are missing the line across the middle"): FireRed's hollow ball (tile +1) has the
    /// dark band across the middle and the button's ring; the band is drawn in the outline's ink, not left clear.
    #[test]
    fn an_empty_ball_has_the_band_across_the_middle_and_the_button_ring() {
        let empty = parts(Ball::Empty);
        assert_ne!(empty[2], Color::NONE, "the band is drawn");
        assert_eq!(empty[2], empty[4], "in the outline's ink");
        assert_eq!(empty[0], Color::NONE, "the halves stay hollow");
        assert_eq!(empty[1], Color::NONE);
    }
}
