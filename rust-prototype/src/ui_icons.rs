//! The menus' drawn pictures (BL-2961 U-4, U-6; step L1): menu entry icons, the selected button's pointer,
//! the gender signs and the item-family pictures, drawn at start from simple shapes into small images
//! (anti-aliased distance fields). Bevy's UI draws rectangles, circles, gradients, shadows, images and
//! text; a triangle or a bag outline is none of those, so each is an image made here. FireRed's own item
//! pictures from the player's ROM replace the item ones later (BL-2964 step E1, BL-2965).
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

/// What a picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    /// The selected menu button's pointer (a right-pointing triangle).
    Pointer,
    Male,
    Female,
    Pokedex,
    /// A Poké Ball.
    Pokemon,
    Bag,
    /// The player (the Trainer Card entry).
    Trainer,
    Save,
    Options,
    Exit,
    /// Item families for the Bag (D-61 note: one drawn picture per family until E1).
    Potion,
    Ball,
    KeyItem,
    Berry,
    Tm,
    /// An HM's disc (tm_case.c ANIM_HM): a dark disc with a gold band, not a TM's.
    Hm,
    /// A TM's disc tinted by its move's type (tm_case.c TintDiscpriteByType): the type's index 0..=18.
    TmType(u8),
    Item,
    /// A place marker (the location chip) and a coin (the money chip).
    Place,
    Coin,
    /// SH-6: the shiny mark by a Pokemon's name (a five-pointed star).
    Star,
    /// The day's mark beside the field's place name (TD-14): a sun, or a moon at night.
    Sun,
    Moon,
}

impl Icon {
    pub const ALL: [Icon; 22] = [
        Icon::Pointer, Icon::Male, Icon::Female, Icon::Pokedex, Icon::Pokemon, Icon::Bag, Icon::Trainer, Icon::Save,
        Icon::Options, Icon::Exit, Icon::Potion, Icon::Ball, Icon::KeyItem, Icon::Berry, Icon::Tm, Icon::Hm, Icon::Item,
        Icon::Place, Icon::Coin, Icon::Star, Icon::Sun, Icon::Moon,
    ];
}

/// The disc a TM or HM item shows (tm_case.c SetDiscSpriteAnim + TintDiscpriteByType): an HM its own, a TM tinted by its move's type.
pub fn machine_icon(data: &firered_native_prototype::core::Data, item: u16) -> Icon {
    if firered_native_prototype::tm_case::is_hm_item(data, item) {
        return Icon::Hm;
    }
    let ty = data.tm_hm_move(item).and_then(|m| data.moves.get(&m)).and_then(|mv| mv.fields.get("type")).and_then(|v| v.trim().parse::<u8>().ok()).unwrap_or(0);
    Icon::TmType(ty.min(18))
}

/// The pictures, made once.
#[derive(Resource, Default)]
pub struct Icons(pub HashMap<Icon, Handle<Image>>);

impl Icons {
    pub fn get(&self, icon: Icon) -> Handle<Image> {
        self.0.get(&icon).cloned().unwrap_or_default()
    }
}

/// Picture size in pixels; drawn at up to 46 px at 720p and 92 at 1440p, so 128 keeps them sharp.
const SIZE: usize = 128;

/// A shape in unit coordinates (0-1 across the picture), with an RGBA colour.
#[derive(Clone, Copy)]
enum Shape {
    Circle { c: Vec2, r: f32 },
    Ring { c: Vec2, r: f32, w: f32 },
    /// A rounded rectangle: centre, half size, corner radius.
    Rect { c: Vec2, h: Vec2, r: f32 },
    /// A line with round ends.
    Line { a: Vec2, b: Vec2, w: f32 },
    Triangle { a: Vec2, b: Vec2, c: Vec2 },
    /// The top half of a disc.
    TopHalf { c: Vec2, r: f32 },
}

impl Shape {
    /// Signed distance in unit coordinates (negative inside).
    fn distance(&self, p: Vec2) -> f32 {
        match *self {
            Shape::Circle { c, r } => p.distance(c) - r,
            Shape::Ring { c, r, w } => (p.distance(c) - r).abs() - w / 2.,
            Shape::Rect { c, h, r } => {
                let q = (p - c).abs() - h + Vec2::splat(r);
                q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.) - r
            }
            Shape::Line { a, b, w } => {
                let (pa, ba) = (p - a, b - a);
                let t = (pa.dot(ba) / ba.length_squared()).clamp(0., 1.);
                (pa - ba * t).length() - w / 2.
            }
            Shape::TopHalf { c, r } => (p.distance(c) - r).max(p.y - c.y),
            Shape::Triangle { a, b, c } => {
                // Inigo Quilez's exact triangle distance.
                let (e0, e1, e2) = (b - a, c - b, a - c);
                let (v0, v1, v2) = (p - a, p - b, p - c);
                let pq0 = v0 - e0 * (v0.dot(e0) / e0.dot(e0)).clamp(0., 1.);
                let pq1 = v1 - e1 * (v1.dot(e1) / e1.dot(e1)).clamp(0., 1.);
                let pq2 = v2 - e2 * (v2.dot(e2) / e2.dot(e2)).clamp(0., 1.);
                let s = (e0.x * e2.y - e0.y * e2.x).signum();
                let d = Vec2::new(pq0.dot(pq0), s * (v0.x * e0.y - v0.y * e0.x))
                    .min(Vec2::new(pq1.dot(pq1), s * (v1.x * e1.y - v1.y * e1.x)))
                    .min(Vec2::new(pq2.dot(pq2), s * (v2.x * e2.y - v2.y * e2.x)));
                -d.x.sqrt() * d.y.signum()
            }
        }
    }
}

/// Draws shapes in order over a clear picture; `None` colour cuts the shape out (clear).
fn draw(layers: &[(Shape, Option<[u8; 4]>)]) -> Image {
    let mut px = vec![0u8; SIZE * SIZE * 4];
    let aa = 1.2 / SIZE as f32;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = Vec2::new((x as f32 + 0.5) / SIZE as f32, (y as f32 + 0.5) / SIZE as f32);
            let mut out = [0f32; 4];
            for (shape, colour) in layers {
                let cover = (0.5 - shape.distance(p) / aa).clamp(0., 1.);
                if cover <= 0. {
                    continue;
                }
                match colour {
                    Some(c) => {
                        let a = cover * f32::from(c[3]) / 255.;
                        for i in 0..3 {
                            out[i] = out[i] * (1. - a) + f32::from(c[i]) / 255. * a;
                        }
                        out[3] = out[3] * (1. - a) + a;
                    }
                    None => {
                        for o in &mut out {
                            *o *= 1. - cover;
                        }
                    }
                }
            }
            let i = (y * SIZE + x) * 4;
            // `out` holds premultiplied colour while drawing; the image stores straight alpha.
            for k in 0..3 {
                px[i + k] = if out[3] > 0. { (out[k] / out[3] * 255.).round().clamp(0., 255.) as u8 } else { 0 };
            }
            px[i + 3] = (out[3] * 255.).round() as u8;
        }
    }
    Image::new(
        Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Each picture's shapes. Colours are the icon's own, drawn in white or the entry's accent where the
/// screen asks for it; the disc behind an icon is drawn by the part, not here.
fn shapes(icon: Icon) -> Vec<(Shape, Option<[u8; 4]>)> {
    const W: [u8; 4] = [255, 255, 255, 255];
    const INK: [u8; 4] = [0x1E, 0x2A, 0x3A, 255];
    const FLAME: [u8; 4] = [0xF0, 0x52, 0x2B, 255];
    const LEAF: [u8; 4] = [0x35, 0xB3, 0x6A, 255];
    const SKY: [u8; 4] = [0x2F, 0x8F, 0xE0, 255];
    const GOLD: [u8; 4] = [0xF2, 0xB0, 0x1E, 255];
    const TEAL: [u8; 4] = [0x17, 0xA7, 0xA0, 255];
    const TEAL_DARK: [u8; 4] = [0x0E, 0x6F, 0x6A, 255];
    const SLATE: [u8; 4] = [0x6B, 0x7A, 0x90, 255];
    const RED: [u8; 4] = [0xC4, 0x3A, 0x17, 255];
    const BERRY: [u8; 4] = [0xC8, 0x3C, 0x8C, 255];
    match icon {
        Icon::Pointer => vec![(Shape::Triangle { a: v(0.18, 0.12), b: v(0.9, 0.5), c: v(0.18, 0.88) }, Some(W))],
        Icon::Male => vec![
            (Shape::Ring { c: v(0.42, 0.58), r: 0.24, w: 0.11 }, Some(W)),
            (Shape::Line { a: v(0.58, 0.42), b: v(0.84, 0.16), w: 0.11 }, Some(W)),
            (Shape::Line { a: v(0.6, 0.16), b: v(0.84, 0.16), w: 0.11 }, Some(W)),
            (Shape::Line { a: v(0.84, 0.16), b: v(0.84, 0.4), w: 0.11 }, Some(W)),
        ],
        Icon::Female => vec![
            (Shape::Ring { c: v(0.5, 0.38), r: 0.24, w: 0.11 }, Some(W)),
            (Shape::Line { a: v(0.5, 0.62), b: v(0.5, 0.92), w: 0.11 }, Some(W)),
            (Shape::Line { a: v(0.34, 0.78), b: v(0.66, 0.78), w: 0.11 }, Some(W)),
        ],
        Icon::Pokedex => vec![
            (Shape::Rect { c: v(0.5, 0.5), h: v(0.28, 0.36), r: 0.08 }, Some(LEAF)),
            (Shape::Rect { c: v(0.5, 0.38), h: v(0.17, 0.11), r: 0.04 }, Some(W)),
            (Shape::Circle { c: v(0.4, 0.7), r: 0.06 }, Some(W)),
            (Shape::Line { a: v(0.52, 0.7), b: v(0.64, 0.7), w: 0.07 }, Some(W)),
        ],
        Icon::Pokemon | Icon::Ball => vec![
            (Shape::Circle { c: v(0.5, 0.5), r: 0.38 }, Some(INK)),
            (Shape::Circle { c: v(0.5, 0.5), r: 0.31 }, Some(W)),
            (Shape::TopHalf { c: v(0.5, 0.5), r: 0.31 }, Some(FLAME)),
            (Shape::Line { a: v(0.16, 0.5), b: v(0.84, 0.5), w: 0.08 }, Some(INK)),
            (Shape::Circle { c: v(0.5, 0.5), r: 0.12 }, Some(INK)),
            (Shape::Circle { c: v(0.5, 0.5), r: 0.065 }, Some(W)),
        ],
        Icon::Bag => vec![
            (Shape::Ring { c: v(0.5, 0.3), r: 0.13, w: 0.08 }, Some(SKY)),
            (Shape::Rect { c: v(0.5, 0.6), h: v(0.3, 0.26), r: 0.1 }, Some(SKY)),
            (Shape::Rect { c: v(0.5, 0.58), h: v(0.07, 0.05), r: 0.02 }, Some(W)),
        ],
        Icon::Trainer => vec![
            (Shape::Circle { c: v(0.5, 0.34), r: 0.15 }, Some(GOLD)),
            (Shape::Rect { c: v(0.5, 0.75), h: v(0.27, 0.15), r: 0.14 }, Some(GOLD)),
        ],
        // A closed notebook: the darker spine on the left, two short lines on the cover.
        Icon::Save => vec![
            (Shape::Rect { c: v(0.52, 0.5), h: v(0.28, 0.34), r: 0.07 }, Some(TEAL_DARK)),
            (Shape::Rect { c: v(0.57, 0.5), h: v(0.23, 0.34), r: 0.07 }, Some(TEAL)),
            (Shape::Rect { c: v(0.41, 0.5), h: v(0.07, 0.34), r: 0. }, Some(TEAL)),
            (Shape::Line { a: v(0.47, 0.36), b: v(0.69, 0.36), w: 0.06 }, Some(W)),
            (Shape::Line { a: v(0.47, 0.5), b: v(0.62, 0.5), w: 0.06 }, Some(W)),
        ],
        Icon::Options => vec![
            (Shape::Line { a: v(0.18, 0.3), b: v(0.82, 0.3), w: 0.07 }, Some(SLATE)),
            (Shape::Line { a: v(0.18, 0.5), b: v(0.82, 0.5), w: 0.07 }, Some(SLATE)),
            (Shape::Line { a: v(0.18, 0.7), b: v(0.82, 0.7), w: 0.07 }, Some(SLATE)),
            (Shape::Ring { c: v(0.36, 0.3), r: 0.07, w: 0.06 }, Some(SLATE)),
            (Shape::Ring { c: v(0.64, 0.5), r: 0.07, w: 0.06 }, Some(SLATE)),
            (Shape::Ring { c: v(0.42, 0.7), r: 0.07, w: 0.06 }, Some(SLATE)),
        ],
        Icon::Exit => vec![
            (Shape::Line { a: v(0.28, 0.2), b: v(0.28, 0.8), w: 0.09 }, Some(RED)),
            (Shape::Line { a: v(0.28, 0.2), b: v(0.55, 0.2), w: 0.09 }, Some(RED)),
            (Shape::Line { a: v(0.28, 0.8), b: v(0.55, 0.8), w: 0.09 }, Some(RED)),
            (Shape::Line { a: v(0.45, 0.5), b: v(0.84, 0.5), w: 0.09 }, Some(RED)),
            (Shape::Line { a: v(0.7, 0.36), b: v(0.84, 0.5), w: 0.09 }, Some(RED)),
            (Shape::Line { a: v(0.7, 0.64), b: v(0.84, 0.5), w: 0.09 }, Some(RED)),
        ],
        Icon::Potion => vec![
            (Shape::Rect { c: v(0.5, 0.2), h: v(0.1, 0.07), r: 0.03 }, Some(SLATE)),
            (Shape::Rect { c: v(0.5, 0.6), h: v(0.24, 0.3), r: 0.12 }, Some([0x9B, 0x59, 0xC8, 255])),
            (Shape::Rect { c: v(0.5, 0.36), h: v(0.08, 0.1), r: 0.02 }, Some([0x9B, 0x59, 0xC8, 255])),
            (Shape::Rect { c: v(0.42, 0.58), h: v(0.05, 0.14), r: 0.05 }, Some([255, 255, 255, 140])),
        ],
        Icon::KeyItem => vec![
            (Shape::Ring { c: v(0.34, 0.5), r: 0.16, w: 0.09 }, Some(GOLD)),
            (Shape::Line { a: v(0.5, 0.5), b: v(0.84, 0.5), w: 0.09 }, Some(GOLD)),
            (Shape::Line { a: v(0.72, 0.5), b: v(0.72, 0.66), w: 0.08 }, Some(GOLD)),
            (Shape::Line { a: v(0.84, 0.5), b: v(0.84, 0.64), w: 0.08 }, Some(GOLD)),
        ],
        Icon::Berry => vec![
            (Shape::Circle { c: v(0.5, 0.58), r: 0.27 }, Some(BERRY)),
            (Shape::Line { a: v(0.5, 0.31), b: v(0.62, 0.14), w: 0.07 }, Some(LEAF)),
            (Shape::Circle { c: v(0.4, 0.5), r: 0.06 }, Some([255, 255, 255, 120])),
        ],
        Icon::Tm => vec![
            (Shape::Circle { c: v(0.5, 0.5), r: 0.36 }, Some(SKY)),
            (Shape::Circle { c: v(0.5, 0.5), r: 0.1 }, Some(W)),
            (Shape::Ring { c: v(0.5, 0.5), r: 0.24, w: 0.03 }, Some([255, 255, 255, 120])),
        ],
        Icon::Hm => vec![
            (Shape::Circle { c: v(0.5, 0.5), r: 0.36 }, Some([0x3A, 0x3F, 0x4D, 255])),
            (Shape::Ring { c: v(0.5, 0.5), r: 0.27, w: 0.05 }, Some(GOLD)),
            (Shape::Circle { c: v(0.5, 0.5), r: 0.1 }, Some(W)),
        ],
        Icon::TmType(ty) => {
            let c = crate::ui_tokens::TYPE_COLOURS[usize::from(ty).min(18)].to_srgba();
            let fill = [(c.red * 255.) as u8, (c.green * 255.) as u8, (c.blue * 255.) as u8, 255];
            vec![
                (Shape::Circle { c: v(0.5, 0.5), r: 0.36 }, Some(fill)),
                (Shape::Circle { c: v(0.5, 0.5), r: 0.1 }, Some(W)),
                (Shape::Ring { c: v(0.5, 0.5), r: 0.24, w: 0.03 }, Some([255, 255, 255, 120])),
            ]
        }
        Icon::Item => vec![
            (Shape::Rect { c: v(0.5, 0.56), h: v(0.28, 0.24), r: 0.06 }, Some(FLAME)),
            (Shape::Rect { c: v(0.5, 0.56), h: v(0.05, 0.24), r: 0. }, Some(GOLD)),
            (Shape::Rect { c: v(0.5, 0.36), h: v(0.31, 0.07), r: 0.04 }, Some(RED)),
        ],
        Icon::Place => vec![(Shape::Circle { c: v(0.5, 0.5), r: 0.42 }, Some(FLAME)), (Shape::Circle { c: v(0.5, 0.5), r: 0.16 }, Some(W))],
        // TD-14: a round sun with eight short rays, gold; a crescent moon, a cool blue that shows on the chip's pale ground.
        Icon::Sun => {
            let mut layers = vec![(Shape::Circle { c: v(0.5, 0.5), r: 0.22 }, Some(GOLD))];
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let d = v(a.cos(), a.sin());
                layers.push((Shape::Line { a: v(0.5, 0.5) + d * 0.33, b: v(0.5, 0.5) + d * 0.43, w: 0.08 }, Some(GOLD)));
            }
            layers
        }
        Icon::Moon => vec![
            (Shape::Circle { c: v(0.46, 0.5), r: 0.36 }, Some([0x4F, 0x62, 0xB8, 255])),
            (Shape::Circle { c: v(0.63, 0.42), r: 0.30 }, None),
        ],
        Icon::Coin => vec![
            (Shape::Circle { c: v(0.5, 0.5), r: 0.42 }, Some(GOLD)),
            (Shape::Ring { c: v(0.5, 0.5), r: 0.3, w: 0.05 }, Some([255, 255, 255, 170])),
            (Shape::Line { a: v(0.5, 0.3), b: v(0.5, 0.7), w: 0.08 }, Some(W)),
        ],
        // Five spikes (outer points on a circle of 0.46, their feet on one of 0.18, each 36 degrees to a side) round a filled middle.
        Icon::Star => {
            let at = |r: f32, deg: f32| {
                let a = deg.to_radians();
                v(0.5 + r * a.sin(), 0.54 - r * a.cos())
            };
            let mut layers: Vec<(Shape, Option<[u8; 4]>)> = (0..5)
                .map(|k| {
                    let tip = k as f32 * 72.;
                    (Shape::Triangle { a: at(0.46, tip), b: at(0.18, tip - 36.), c: at(0.18, tip + 36.) }, Some(W))
                })
                .collect();
            layers.push((Shape::Circle { c: v(0.5, 0.54), r: 0.2 }, Some(W)));
            layers
        }
    }
}

/// Makes every picture once (Startup).
pub fn setup(mut c: Commands, mut images: ResMut<Assets<Image>>) {
    let mut icons = Icons::default();
    for icon in Icon::ALL.into_iter().chain((0..19).map(Icon::TmType)) {
        icons.0.insert(icon, images.add(draw(&shapes(icon))));
    }
    c.insert_resource(icons);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_has_something_drawn_and_clear_corners() {
        for icon in Icon::ALL.into_iter().chain((0..19).map(Icon::TmType)) {
            let img = draw(&shapes(icon));
            let data = img.data.as_ref().unwrap();
            let alpha = |x: usize, y: usize| data[(y * SIZE + x) * 4 + 3];
            let covered = (0..SIZE * SIZE).filter(|i| data[i * 4 + 3] > 128).count();
            assert!(covered > SIZE * SIZE / 40, "{icon:?} draws almost nothing ({covered} px)");
            assert_eq!(alpha(0, 0), 0, "{icon:?} corner");
            assert_eq!(alpha(SIZE - 1, SIZE - 1), 0, "{icon:?} corner");
        }
    }

    /// An HM's disc is its own picture, and a TM's takes its move's type (tm_case.c SetDiscSpriteAnim, TintDiscpriteByType).
    #[test]
    fn a_tm_disc_takes_its_types_colour_and_an_hm_has_its_own() {
        let data = firered_native_prototype::core::Data::source();
        let hm = machine_icon(&data, data.ids["ITEM_HM01"]);
        let water = machine_icon(&data, data.ids["ITEM_TM03"]);
        let rock = machine_icon(&data, data.ids["ITEM_TM39"]);
        assert_eq!(hm, Icon::Hm);
        assert!(matches!(water, Icon::TmType(_)) && matches!(rock, Icon::TmType(_)));
        assert_ne!(water, rock, "water and rock discs differ");
        assert_ne!(draw(&shapes(water)).data, draw(&shapes(rock)).data);
        assert_ne!(draw(&shapes(hm)).data, draw(&shapes(water)).data);
    }

    #[test]
    fn the_pointer_points_right() {
        let img = draw(&shapes(Icon::Pointer));
        let data = img.data.as_ref().unwrap();
        let alpha = |x: usize, y: usize| data[(y * SIZE + x) * 4 + 3];
        // Its tip is on the right at mid-height; its back edge on the left is full height.
        assert!(alpha(SIZE * 85 / 100, SIZE / 2) > 200);
        assert_eq!(alpha(SIZE * 85 / 100, SIZE / 6), 0);
        assert!(alpha(SIZE * 22 / 100, SIZE / 6) > 200);
    }
}
