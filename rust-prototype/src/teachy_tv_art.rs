//! The TEACHY TV's own screen pictures as FireRed draws them (data/teachy_tv.json, made by tools/import_teachy_tv.py from graphics/teachy_tv: the frame
//! (BG1, gTeachyTvScreen_Tilemap) and the title (gTeachyTvTitle_Tilemap) composed from tiles.png and the four palettes of palettes.pal). Nothing is typed in:
//! a pixel is a character of `alphabet` (the colour's number in `colors`) or '.' for clear.
use serde::Deserialize;

/// The picture's size in FireRed's pixels (30 x 20 cells).
pub const WIDTH: u32 = 240;
pub const HEIGHT: u32 = 160;

#[derive(Deserialize)]
pub struct Art {
    alphabet: String,
    colors: Vec<[u8; 3]>,
    screen: Vec<String>,
    title: Vec<String>,
}

impl Art {
    pub fn source() -> Self {
        serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/teachy_tv.json"))).expect("Original Teachy TV pictures")
    }

    fn picture(&self, rows: &[String]) -> (u32, u32, Vec<u8>) {
        assert_eq!(rows.len() as u32, HEIGHT, "the imported Teachy TV picture is {} rows", rows.len());
        let mut rgba = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
        for (y, row) in rows.iter().enumerate() {
            assert_eq!(row.chars().count() as u32, WIDTH, "row {y} of the imported Teachy TV picture");
            for (x, c) in row.chars().enumerate() {
                if c == '.' {
                    continue;
                }
                let n = self.alphabet.find(c).unwrap_or_else(|| panic!("Teachy TV pixel {c:?} is no colour of the alphabet"));
                let [r, g, b] = self.colors[n];
                rgba[(y * WIDTH as usize + x) * 4..][..4].copy_from_slice(&[r, g, b, 255]);
            }
        }
        (WIDTH, HEIGHT, rgba)
    }

    /// The TV's frame as RGBA: opaque where the frame is, clear where its screen is (what lies behind shows there).
    pub fn frame(&self) -> (u32, u32, Vec<u8>) {
        self.picture(&self.screen)
    }

    /// The title's cells as RGBA (the same size, clear where the title has nothing).
    pub fn title(&self) -> (u32, u32, Vec<u8>) {
        self.picture(&self.title)
    }
}

/// Where the 240 x 160 picture goes on a window of this size, in window pixels `(x, y, width, height)`: the biggest 3 : 2 picture that fits, in the middle.
pub fn fit(window_w: f32, window_h: f32) -> (f32, f32, f32, f32) {
    let scale = (window_w / WIDTH as f32).min(window_h / HEIGHT as f32);
    let (w, h) = (WIDTH as f32 * scale, HEIGHT as f32 * scale);
    ((window_w - w) / 2., (window_h - h) / 2., w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_fits_the_window_in_the_middle_at_three_to_two() {
        assert_eq!(fit(1920., 1080.), (240., 0., 1620., 1080.));
        assert_eq!(fit(960., 1080.), (0., 270., 960., 640.));
        assert_eq!(fit(240., 160.), (0., 0., 240., 160.));
    }

    /// The frame is a frame: cut open in the middle for the screen (clear pixels) with a border round it (opaque pixels), and every pixel's colour is one of
    /// the palettes'.
    #[test]
    fn the_frame_has_a_screen_cut_out_of_it_and_a_border() {
        let (w, h, rgba) = Art::source().frame();
        assert_eq!((w, h, rgba.len() as u32), (WIDTH, HEIGHT, WIDTH * HEIGHT * 4));
        let alpha = |x: u32, y: u32| rgba[((y * WIDTH + x) * 4 + 3) as usize];
        let clear = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y))).filter(|&(x, y)| alpha(x, y) == 0).count();
        let opaque = (WIDTH * HEIGHT) as usize - clear;
        assert!(clear > 0 && opaque > 0, "clear {clear}, opaque {opaque}");
        // the middle of the screen is open, the corners are not
        assert_eq!(alpha(WIDTH / 2, 60), 0, "the TV's screen is open in the middle");
        assert!(alpha(0, 0) == 255 || alpha(WIDTH - 1, HEIGHT - 1) == 255, "a border stands at the corners");
    }

    #[test]
    fn the_title_is_the_same_size_and_not_empty() {
        let (w, h, rgba) = Art::source().title();
        assert_eq!((w, h), (WIDTH, HEIGHT));
        assert!(rgba.chunks(4).any(|p| p[3] == 255), "the title draws something");
    }
}
