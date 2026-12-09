//! The braille sign's window: FireRed's braille font drawn from its own picture (data/braille.json, made by tools/import_braille.py from
//! graphics/fonts/braille.png), and the blinking text cursor sprite (graphics/fonts/down_arrow_3.png) after the line while the sign
//! waits (`BrailleCursorToggle`). No font of the system is used: the dialogue's page is only a carrier of the cells.
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::field_screen::Field;
use firered_native_prototype::braille;

/// The pictures drawn are the game's pixels at this many screen pixels each.
pub const SCALE: f32 = 2.;

/// The window's picture of the cells.
#[derive(Component)]
pub struct BrailleWindow;
/// The text cursor sprite.
#[derive(Component)]
pub struct BrailleCursor;
/// BRAILLE READING (core::Rules::braille_reading): the words the sign was written with, in small letters under the dots.
#[derive(Component)]
pub struct BrailleReading;

/// What is drawn now: the page the picture is of, the cursor's picture, and the frames the cursor has bobbed.
#[derive(Default)]
pub struct Drawn {
    page: String,
    cursor: Option<Handle<Image>>,
    frames: f32,
}

fn make(images: &mut Assets<Image>, (w, h, rgba): (u32, u32, Vec<u8>)) -> Handle<Image> {
    assert!(w > 0 && h > 0, "an empty braille picture ({w} x {h}): no page of cells is empty (braille::cells_of)");
    let mut image = Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, rgba, TextureFormat::Rgba8UnormSrgb, default());
    image.sampler = ImageSampler::nearest();
    images.add(image)
}

pub fn draw(
    simulation: Res<crate::Simulation>,
    field: Res<Field>,
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    mut font: Local<Option<braille::Font>>,
    mut drawn: Local<Drawn>,
    mut window: Query<(&mut Node, &mut ImageNode), (With<BrailleWindow>, Without<BrailleCursor>, Without<BrailleReading>)>,
    mut cursor: Query<(&mut Node, &mut ImageNode), (With<BrailleCursor>, Without<BrailleWindow>, Without<BrailleReading>)>,
    mut reading: Query<(&mut Node, &mut Text), (With<BrailleReading>, Without<BrailleWindow>, Without<BrailleCursor>)>,
) {
    let font = font.get_or_insert_with(braille::Font::source);
    let cells = simulation.game.dialogue.as_ref().and_then(|(_, pages, i)| pages.get(*i)).and_then(|page| braille::cells_of(page).map(|c| (page.clone(), c)));
    for (mut node, mut image) in &mut window {
        match &cells {
            Some((page, lines)) => {
                if drawn.page != *page {
                    let (w, h, rgba) = font.picture(lines);
                    image.image = make(&mut images, (w, h, rgba));
                    node.width = px(w as f32 * SCALE);
                    node.height = px(h as f32 * SCALE);
                    drawn.page = page.clone();
                }
                node.display = Display::Flex;
            }
            None => {
                node.display = Display::None;
                drawn.page.clear();
            }
        }
    }
    // The reading shows while the page it was kept with is up (the field keeps it under Modern only).
    for (mut node, mut text) in &mut reading {
        match cells.as_ref().zip(field.braille_reading.as_ref()).filter(|((page, _), (kept, _))| page == kept) {
            Some((_, (_, words))) => {
                let words = words.join("\n");
                if text.0 != words {
                    text.0 = words;
                }
                node.display = Display::Flex;
            }
            None => node.display = Display::None,
        }
    }
    for (mut node, mut image) in &mut cursor {
        let at = cells.as_ref().zip(field.braille_cursor);
        let Some((_, (x, y))) = at else {
            node.display = Display::None;
            drawn.frames = 0.;
            continue;
        };
        let handle = drawn.cursor.get_or_insert_with(|| make(&mut images, font.cursor_picture())).clone();
        if image.image != handle {
            image.image = handle;
        }
        // CURSOR_DELAY frames of the game's 60 a second between its steps.
        drawn.frames += time.delta_secs() * 60.;
        let (left, top) = braille::cursor_in_window(x, y);
        node.left = px(left * SCALE);
        node.top = px((top + f32::from(font.cursor_bob(drawn.frames as u32))) * SCALE);
        node.display = Display::Flex;
    }
}
