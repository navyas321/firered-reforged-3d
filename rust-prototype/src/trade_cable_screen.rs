//! The cable part of an in-game trade, drawn (D-567): FireRed's trade_scene.c screens for the states trade_cable.rs lists, in the GBA's
//! 240 by 160 pixels scaled to the window's height. The GBA, its cable, the link-mon glows and the two crossing pictures are drawn
//! from plain shapes in FireRed's layout (the design's plain-shapes fallback, used when the ROM's trade art is not there) and
//! each frame's place comes from `trade_cable::cable`. Fades go over everything, the stage included.
use super::evolution_screen::{Evolution, Phase};
use super::persistence::Session;
use super::trade_cable::{self, Art};
use super::ui_parts::Portrait;
use super::ui_tokens as t;
use bevy::prelude::*;

/// The pieces of the cable part, spawned once per trade and moved every frame.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Piece {
    /// Black behind the cable part's own pictures.
    Backdrop,
    /// The black that fades over everything.
    Cover,
    /// The GBA's body and its screen, the screen's flash.
    Body,
    Screen,
    Flash,
    /// The cable (a band down from the top to the GBA), its plug and the link mon's glow.
    Cable,
    Plug,
    Glow,
    /// The close-up of the cable: its band and the two glows.
    Band,
    Link(usize),
    /// The two pictures crossing.
    Pic(usize),
    /// The white blend over the close-up.
    White,
}

#[derive(Resource, Default)]
pub(super) struct CableUi {
    root: Option<Entity>,
}

const GBA: Vec2 = Vec2::new(240., 160.);
/// The GBA's body and its screen in pixels at one-to-one.
const BODY: Vec2 = Vec2::new(64., 40.);
const SCREEN: Vec2 = Vec2::new(44., 28.);

fn percent_x(px: f32) -> Val {
    percent(px / GBA.x * 100.)
}
fn percent_y(px: f32) -> Val {
    percent(px / GBA.y * 100.)
}

/// A node `size` pixels across with its centre at (`x`, `y`).
fn place(node: &mut Node, x: f32, y: f32, size: Vec2) {
    node.left = percent_x(x - size.x / 2.);
    node.top = percent_y(y - size.y / 2.);
    node.width = percent_x(size.x);
    node.height = percent_y(size.y);
}

pub(super) fn draw(
    mut c: Commands,
    evo: Res<Evolution>,
    session: Res<Session>,
    portraits: Res<super::portraits::Portraits>,
    server: Res<AssetServer>,
    mut ui: ResMut<CableUi>,
    mut pieces: Query<(&Piece, &mut Node, &mut BackgroundColor, &mut Visibility)>,
) {
    let view = evo.run.as_ref().filter(|r| r.trade.is_some()).and_then(|r| match r.phase {
        Phase::Hold(t) => trade_cable::cable(super::evolution_screen::trade_mode(r), t).map(|v| (r, v)),
        _ => None,
    });
    let Some((run, cable)) = view else {
        if let Some(root) = ui.root.take() {
            c.entity(root).despawn();
        }
        return;
    };
    if ui.root.is_none() {
        let full = Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() };
        // The two portraits are the trade's own two kinds (a boxed trade's too: the Pokemon sent is the box's, not the party slot's).
        let (from, into) = super::evolution_screen::trade_keys(run, &session);
        let pics = [portraits.of_kind(&server, &from), portraits.of_kind(&server, &into)];
        let root = c
            .spawn((full.clone(), GlobalZIndex(t::MENU_Z + 1), Visibility::Inherited))
            .with_children(|root| {
                // As black as the first frame's update makes it (clear for a cable with no art yet): not one black frame before it.
                root.spawn((Piece::Backdrop, full.clone(), BackgroundColor(Color::srgba(0., 0., 0., if cable.art == Art::None { 0. } else { 1. }))));
                // The GBA's 240 by 160 box, the window's height, in the middle.
                root.spawn(Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, ..default() }).with_children(|w| {
                    w.spawn(Node { height: percent(100.), aspect_ratio: Some(GBA.x / GBA.y), overflow: Overflow::clip(), ..default() }).with_children(|b| {
                        let part = |b: &mut ChildSpawnerCommands, p: Piece, color: Color, round: bool| {
                            let n = Node { position_type: PositionType::Absolute, ..default() };
                            let radius = if round { BorderRadius::all(percent(50.)) } else { BorderRadius::ZERO };
                            b.spawn((p, n, BackgroundColor(color), radius, Visibility::Hidden));
                        };
                        part(b, Piece::Band, Color::srgb(0.32, 0.36, 0.45), false);
                        part(b, Piece::Cable, Color::srgb(0.30, 0.33, 0.42), false);
                        part(b, Piece::Body, Color::srgb(0.62, 0.64, 0.72), false);
                        part(b, Piece::Screen, Color::srgb(0.12, 0.2, 0.5), false);
                        part(b, Piece::Flash, Color::srgba(1., 1., 1., 0.), false);
                        part(b, Piece::Plug, Color::srgb(0.18, 0.2, 0.28), false);
                        part(b, Piece::Glow, Color::srgb(0.85, 0.95, 1.), true);
                        part(b, Piece::Link(0), Color::srgb(0.85, 0.95, 1.), true);
                        part(b, Piece::Link(1), Color::srgb(0.85, 0.95, 1.), true);
                        for (i, pic) in pics.iter().enumerate() {
                            let n = Node { position_type: PositionType::Absolute, ..default() };
                            let radius = BorderRadius::all(percent(8.));
                            match pic {
                                Portrait::Model(h) | Portrait::Battle(h) | Portrait::Icon(h) | Portrait::Item(h) => {
                                    b.spawn((Piece::Pic(i), n, radius, ImageNode::new(h.clone()), BackgroundColor(Color::NONE), Visibility::Hidden));
                                }
                                Portrait::Letter(_) => {
                                    b.spawn((Piece::Pic(i), n, radius, BackgroundColor(Color::srgb(0.9, 0.9, 0.9)), Visibility::Hidden));
                                }
                            }
                        }
                    });
                });
                root.spawn((Piece::White, full.clone(), BackgroundColor(Color::srgba(1., 1., 1., 0.)), Visibility::Hidden));
                root.spawn((Piece::Cover, full.clone(), BackgroundColor(Color::srgba(0., 0., 0., 0.))));
            })
            .id();
        ui.root = Some(root);
        return;
    }
    for (piece, mut node, mut color, mut vis) in &mut pieces {
        let mut shown = false;
        match (*piece, cable.art) {
            (Piece::Backdrop, art) => color.0 = Color::srgba(0., 0., 0., if art == Art::None { 0. } else { 1. }),
            (Piece::Cover, _) => color.0 = Color::srgba(0., 0., 0., cable.cover),
            (Piece::Body, Art::Close { mag, .. }) => {
                shown = true;
                place(&mut node, 120., 80., BODY * mag);
            }
            (Piece::Screen, Art::Close { mag, .. }) => {
                shown = true;
                place(&mut node, 120., 80., SCREEN * mag);
            }
            (Piece::Flash, Art::Close { mag, flash }) => {
                shown = true;
                place(&mut node, 120., 80., SCREEN * mag);
                color.0 = Color::srgba(1., 1., 1., flash);
            }
            (Piece::Body, Art::Map { scroll, .. }) => {
                shown = true;
                place(&mut node, 120., 80. + scroll, BODY);
            }
            (Piece::Screen, Art::Map { scroll, .. }) => {
                shown = true;
                place(&mut node, 120., 80. + scroll, SCREEN);
            }
            (Piece::Flash, Art::Map { scroll, flash, .. }) => {
                shown = true;
                place(&mut node, 120., 80. + scroll, SCREEN);
                color.0 = Color::srgba(1., 1., 1., flash);
            }
            (Piece::Cable, Art::Map { scroll, .. }) => {
                // The cable comes down from above the screen to the GBA's top edge.
                shown = true;
                let bottom = 80. + scroll - BODY.y / 2.;
                place(&mut node, 128., bottom / 2. - 80., Vec2::new(4., bottom + 160.));
            }
            (Piece::Plug, Art::Map { scroll, plug: Some(y), .. }) => {
                shown = true;
                place(&mut node, 128., y + scroll, Vec2::new(8., 12.));
            }
            (Piece::Glow, Art::Map { glow: Some(y), .. }) => {
                shown = true;
                place(&mut node, 128., y, Vec2::splat(16.));
            }
            (Piece::Band, Art::Cross { .. }) => {
                shown = true;
                place(&mut node, 120., 80., Vec2::new(44., 160.));
            }
            (Piece::Link(i), Art::Cross { glows, .. }) => {
                shown = true;
                place(&mut node, glows[i].0, glows[i].1, Vec2::splat(20.));
            }
            (Piece::Pic(i), Art::Cross { pics: Some(p), .. }) => {
                shown = true;
                place(&mut node, p[i].0, p[i].1, Vec2::splat(64.));
            }
            (Piece::White, Art::Cross { white, .. }) => {
                shown = white > 0.;
                color.0 = Color::srgba(1., 1., 1., white);
            }
            _ => {}
        }
        // The backdrop and the cover are always there; the rest by what the picture holds.
        *vis = if shown || matches!(*piece, Piece::Backdrop | Piece::Cover) { Visibility::Inherited } else { Visibility::Hidden };
    }
}
