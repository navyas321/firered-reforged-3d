//! The TEACHY TV's own screen pictures as FireRed draws them (data/teachy_tv.json, made by tools/import_teachy_tv.py from graphics/teachy_tv: the frame
//! (BG1, gTeachyTvScreen_Tilemap) and the title (gTeachyTvTitle_Tilemap) composed from tiles.png and the four palettes of palettes.pal). Nothing is typed in:
//! a pixel is a character of `alphabet` (the colour's number in `colors`) or '.' for clear.
use serde::Deserialize;

use crate::teachy_tv_host::{noise_flips, Draw, Piece, NOISE_COLUMNS, NOISE_ROWS};

/// The picture's size in FireRed's pixels (30 x 20 cells).
pub const WIDTH: u32 = 240;
pub const HEIGHT: u32 = 160;

#[derive(Deserialize)]
pub struct Art {
    alphabet: String,
    colors: Vec<[u8; 3]>,
    screen: Vec<String>,
    title: Vec<String>,
    /// The static's tile, 8 rows of 8 characters of `alphabet` ('.' clear).
    noise: Vec<String>,
    /// sBg1EndGraphic: 16 rows of 64 characters of `alphabet` ('.' clear).
    end_card: Vec<String>,
    route1: Route1,
    sprites: Sprites,
}

/// The Route 1 piece BG3 holds behind the frame: `rows` hold two hex digits a pixel, the number of a colour of `colors`; `scroll` is the BG's hardware offset at the TV's start.
#[derive(Deserialize)]
struct Route1 {
    width: u32,
    height: u32,
    scroll: [i32; 2],
    colors: Vec<[u8; 3]>,
    rows: Vec<String>,
}

/// A sprite sheet: `rows` hold a hex digit a pixel, the number of a colour of `colors` ('.' clear), frames of `frame_width` x `frame_height` side by side
/// or one over the other.
#[derive(Deserialize)]
struct Sheet {
    frame_width: u32,
    frame_height: u32,
    colors: Vec<[u8; 3]>,
    rows: Vec<String>,
}

#[derive(Deserialize)]
struct Sprites {
    host: Sheet,
    grass: Sheet,
    grass_pattern: Vec<u8>,
}

impl Sheet {
    fn width(&self) -> u32 {
        self.rows[0].chars().count() as u32
    }

    /// Frame `n` (counted along the sheet, left to right then top to bottom) as RGBA, `hflip` mirrored across (the east-facing frames of the host).
    fn frame(&self, n: u32, hflip: bool) -> (u32, u32, Vec<u8>) {
        let (fw, fh) = (self.frame_width, self.frame_height);
        let per_row = self.width() / fw;
        let (ox, oy) = ((n % per_row) * fw, (n / per_row) * fh);
        let mut rgba = vec![0u8; (fw * fh * 4) as usize];
        for y in 0..fh {
            let row: Vec<char> = self.rows[(oy + y) as usize].chars().collect();
            for x in 0..fw {
                let c = row[(ox + x) as usize];
                if c == '.' {
                    continue;
                }
                let [r, g, b] = self.colors[c.to_digit(16).expect("a hex digit") as usize];
                let dx = if hflip { fw - 1 - x } else { x };
                rgba[((y * fw + dx) * 4) as usize..][..4].copy_from_slice(&[r, g, b, 255]);
            }
        }
        (fw, fh, rgba)
    }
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

    /// The Route 1 piece (256 x 144) as RGBA, opaque everywhere (colour 0 is the backdrop's black where both of its layers are clear).
    pub fn route1(&self) -> (u32, u32, Vec<u8>) {
        let r = &self.route1;
        let mut rgba = vec![0u8; (r.width * r.height * 4) as usize];
        for (y, row) in r.rows.iter().enumerate() {
            for x in 0..r.width as usize {
                let n = usize::from_str_radix(&row[2 * x..2 * x + 2], 16).expect("two hex digits");
                let [cr, cg, cb] = r.colors[n];
                rgba[(y * r.width as usize + x) * 4..][..4].copy_from_slice(&[cr, cg, cb, 255]);
            }
        }
        (r.width, r.height, rgba)
    }

    /// The BG's hardware offset when the screen starts (the picture's corner lies at its negative on the 240 x 160 screen).
    pub fn route1_scroll(&self) -> (i32, i32) {
        (self.route1.scroll[0], self.route1.scroll[1])
    }

    /// The POKe DUDE host's frame `n` (0 to 8, 16 x 32) as RGBA; `hflip` for the animation's flipped frames (sAnim_FaceEast, sAnim_GoEast).
    pub fn host_frame(&self, n: u32, hflip: bool) -> (u32, u32, Vec<u8>) {
        self.sprites.host.frame(n, hflip)
    }

    /// The tall grass's frame `n` (0 to 4, 16 x 16) as RGBA.
    pub fn grass_frame(&self, n: u32) -> (u32, u32, Vec<u8>) {
        self.sprites.grass.frame(n, false)
    }

    /// The static's tile as RGBA (8 x 8), flipped across and/or down.
    pub fn noise_tile(&self, hflip: bool, vflip: bool) -> Vec<u8> {
        assert_eq!(self.noise.len(), 8, "the imported static tile is 8 rows");
        let mut rgba = vec![0u8; 8 * 8 * 4];
        for (y, row) in self.noise.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '.' {
                    continue;
                }
                let n = self.alphabet.find(c).unwrap_or_else(|| panic!("Teachy TV pixel {c:?} is no colour of the alphabet"));
                let [r, g, b] = self.colors[n];
                let (dx, dy) = (if hflip { 7 - x } else { x }, if vflip { 7 - y } else { y });
                rgba[(dy * 8 + dx) * 4..][..4].copy_from_slice(&[r, g, b, 255]);
            }
        }
        rgba
    }

    /// The end card as RGBA (64 x 16).
    pub fn end_card(&self) -> (u32, u32, Vec<u8>) {
        assert_eq!(self.end_card.len(), 16, "the imported end card is 16 rows");
        let mut rgba = vec![0u8; 64 * 16 * 4];
        for (y, row) in self.end_card.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '.' {
                    continue;
                }
                let n = self.alphabet.find(c).unwrap_or_else(|| panic!("Teachy TV pixel {c:?} is no colour of the alphabet"));
                let [r, g, b] = self.colors[n];
                rgba[(y * 64 + x) * 4..][..4].copy_from_slice(&[r, g, b, 255]);
            }
        }
        (64, 16, rgba)
    }

    /// sGrassAnimArray's cells.
    pub fn grass_pattern(&self) -> Vec<u8> {
        self.sprites.grass_pattern.clone()
    }

    /// The whole 240 x 160 picture the TV shows as RGBA, all opaque: the backdrop's black, then each of `draws` (back to front: `Choreo::draws`), then the frame over them
    /// (BG1 is in front of the picture and the sprites that run behind its bars), then the title's cells over all of it when `title` is set.
    pub fn scene(&self, draws: &[Draw], title: bool) -> Vec<u8> {
        let mut out = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
        out.chunks_mut(4).for_each(|p| p[3] = 255);
        for d in draws {
            if d.piece == Piece::EndCard {
                continue;      // BG1: drawn over the frame, below
            }
            if let Piece::Noise { seed } = d.piece {
                for i in 0..NOISE_COLUMNS * NOISE_ROWS {
                    let (hflip, vflip) = noise_flips(seed, i);
                    let tile = self.noise_tile(hflip, vflip);
                    let (cx, cy) = (d.x + 8 * (i % NOISE_COLUMNS) as i32, d.y + 8 * (i / NOISE_COLUMNS) as i32);
                    for (n, px) in tile.chunks(4).enumerate() {
                        let (x, y) = (cx + (n % 8) as i32, cy + (n / 8) as i32);
                        if px[3] == 255 && (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
                            let dst = ((y as u32 * WIDTH + x as u32) * 4) as usize;
                            out[dst..dst + 4].copy_from_slice(px);
                        }
                    }
                }
                continue;
            }
            let ((w, h, rgba), rows, x, y) = match d.piece {
                Piece::Noise { .. } | Piece::EndCard => unreachable!("drawn above"),
                Piece::Route => (self.route1(), (0, self.route1.height), d.x, d.y),
                Piece::Host { frame, hflip } => (self.host_frame(frame, hflip), (0, 32), d.x, d.y),
                Piece::Grass { frame, rows } => (self.grass_frame(frame), rows, d.x, d.y),
            };
            let top = match d.piece {
                Piece::Grass { rows, .. } => rows.0 as i32,
                _ => 0,
            };
            for sy in rows.0..rows.1.min(h) {
                let py = y + sy as i32 - top;
                if !(0..HEIGHT as i32).contains(&py) {
                    continue;
                }
                for sx in 0..w {
                    let px = x + sx as i32;
                    if !(0..WIDTH as i32).contains(&px) {
                        continue;
                    }
                    let src = ((sy * w + sx) * 4) as usize;
                    if rgba[src + 3] == 255 {
                        let dst = ((py as u32 * WIDTH + px as u32) * 4) as usize;
                        out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
                    }
                }
            }
        }
        let mut over = vec![self.frame().2];
        if let Some(card) = draws.iter().find(|d| d.piece == Piece::EndCard) {
            let (w, h, rgba) = self.end_card();
            let mut layer = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let (px, py) = (card.x + x, card.y + y);
                    let src = ((y as u32 * w + x as u32) * 4) as usize;
                    if rgba[src + 3] == 255 && (0..WIDTH as i32).contains(&px) && (0..HEIGHT as i32).contains(&py) {
                        let dst = ((py as u32 * WIDTH + px as u32) * 4) as usize;
                        layer[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
                    }
                }
            }
            over.push(layer);
        }
        if title {
            over.push(self.title().2);
        }
        for layer in over {
            for (dst, src) in out.chunks_mut(4).zip(layer.chunks(4)) {
                if src[3] == 255 {
                    dst.copy_from_slice(src);
                }
            }
        }
        out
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
        // (1920 - 1620) / 2 = 150: the old 240 was an arithmetic slip in this test, the function is unchanged
        assert_eq!(fit(1920., 1080.), (150., 0., 1620., 1080.));
        assert_eq!(fit(960., 1080.), (0., 220., 960., 640.));      // (1080 - 640) / 2: the old 270 was the same slip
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
    fn the_route_1_piece_is_256_by_144_all_opaque_and_the_scroll_is_the_cs() {
        let art = Art::source();
        let (w, h, rgba) = art.route1();
        assert_eq!((w, h, rgba.len()), (256, 144, 256 * 144 * 4));
        assert!(rgba.chunks(4).all(|p| p[3] == 255));
        assert!(rgba.chunks(4).any(|p| p[..3] != [0, 0, 0]), "it is a picture, not a black sheet");
        assert_eq!(art.route1_scroll(), (-16, 40));
    }

    #[test]
    fn the_host_sheet_has_nine_frames_of_16_by_32_each_a_figure_on_a_clear_ground() {
        let art = Art::source();
        for n in 0..9 {
            let (w, h, rgba) = art.host_frame(n, false);
            assert_eq!((w, h, rgba.len()), (16, 32, 16 * 32 * 4));
            let drawn = rgba.chunks(4).filter(|p| p[3] == 255).count();
            assert!(drawn > 40 && drawn < 400, "frame {n} draws {drawn} pixels");
        }
        let (_, _, a) = art.host_frame(2, false);
        let (_, _, b) = art.host_frame(2, true);
        assert_ne!(a, b, "the flipped frame is the mirror");
        let mirror = |rgba: &[u8], x: usize, y: usize| rgba[(y * 16 + x) * 4..][..4].to_vec();
        assert!((0..32).all(|y| (0..16).all(|x| mirror(&a, x, y) == mirror(&b, 15 - x, y))));
    }

    #[test]
    fn the_grass_sheet_has_five_frames_of_16_by_16_and_the_pattern_144_cells() {
        let art = Art::source();
        for n in 0..5 {
            let (w, h, rgba) = art.grass_frame(n);
            assert_eq!((w, h), (16, 16));
            assert!(rgba.chunks(4).any(|p| p[3] == 255), "grass frame {n} draws something");
        }
        let pattern = art.grass_pattern();
        assert_eq!(pattern.len(), 144);
        assert!(pattern.iter().all(|&c| c <= 1));
    }

    #[test]
    fn the_end_card_is_64_by_16_and_is_drawn_over_the_frame_at_tile_20_10() {
        let art = Art::source();
        let (w, h, rgba) = art.end_card();
        assert_eq!((w, h, rgba.len()), (64, 16, 64 * 16 * 4));
        assert!(rgba.chunks(4).any(|p| p[3] == 255), "it draws something");
        let none = art.scene(&[], false);
        let card = art.scene(&[Draw { piece: Piece::EndCard, x: 160, y: 80 }], false);
        let inside = |i: usize| {
            let (x, y) = ((i % WIDTH as usize) as i32, (i / WIDTH as usize) as i32);
            (160..224).contains(&x) && (80..96).contains(&y)
        };
        assert!(none.chunks(4).zip(card.chunks(4)).enumerate().all(|(i, (p, q))| p == q || inside(i)), "only the card's 64 x 16 box changes");
        assert!(none != card, "and it does change");
    }

    #[test]
    fn the_title_is_the_same_size_and_not_empty() {
        let (w, h, rgba) = Art::source().title();
        assert_eq!((w, h), (WIDTH, HEIGHT));
        assert!(rgba.chunks(4).any(|p| p[3] == 255), "the title draws something");
    }

    #[test]
    fn the_scene_is_opaque_the_route_picture_shows_through_the_frames_screen_and_the_frame_stays_over_it() {
        let art = Art::source();
        let route = vec![Draw { piece: Piece::Route, x: 16, y: -40 }];
        let scene = art.scene(&route, false);
        assert_eq!(scene.len() as u32, WIDTH * HEIGHT * 4);
        assert!(scene.chunks(4).all(|p| p[3] == 255));
        let (rw, _, rgba) = art.route1();
        // a pixel in the open middle of the screen is the route picture's pixel under it
        let at = |buf: &[u8], x: u32, y: u32, w: u32| buf[((y * w + x) * 4) as usize..][..3].to_vec();
        assert_eq!(at(&scene, 120, 60, WIDTH), at(&rgba, 120 - 16, 60 + 40, rw));
        // a pixel the frame draws is the frame's, not the picture's
        let (_, _, frame) = art.frame();
        let (fx, fy) = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y))).find(|&(x, y)| frame[((y * WIDTH + x) * 4 + 3) as usize] == 255).unwrap();
        assert_eq!(at(&scene, fx, fy, WIDTH), at(&frame, fx, fy, WIDTH));
    }

    #[test]
    fn the_host_and_his_grass_are_drawn_over_the_picture_and_under_the_frame() {
        let art = Art::source();
        let mut c = crate::teachy_tv_host::Choreo::new(art.grass_pattern());
        let bare = art.scene(&[Draw { piece: Piece::Route, x: 16, y: -40 }], false);      // (the static of the list's first frames is not what this compares)
        for _ in 0..(64 + 134 + 35 + 1 + 112 + 1) {
            c.tick();
        }
        let talking = art.scene(&c.draws(), false);
        let changed = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count();
        let host = changed(&bare, &talking);
        assert!(host > 60 && host < 16 * 32, "the host changes {host} pixels, a figure that fits his 16 x 32 sprite");
        // every changed pixel lies inside the host's 16 x 32 box (112, 40)
        for (i, (p, q)) in bare.chunks(4).zip(talking.chunks(4)).enumerate() {
            if p != q {
                let (x, y) = ((i as u32 % WIDTH) as i32, (i as u32 / WIDTH) as i32);
                assert!((112..128).contains(&x) && (40..72).contains(&y), "pixel ({x}, {y}) changed outside his box");
            }
        }
        c.walk_into_grass();
        for _ in 0..20 {
            c.tick();
        }
        let walking = art.scene(&c.draws(), false);
        assert_ne!(walking, talking, "he walks and the picture goes by");
    }

    #[test]
    fn the_static_is_opaque_over_its_rectangle_changes_with_the_seed_and_leaves_the_rest_alone() {
        let art = Art::source();
        let route = Draw { piece: Piece::Route, x: 16, y: -40 };
        let with = |seed: u32| art.scene(&[route, Draw { piece: Piece::Noise { seed }, x: 16, y: 8 }], false);
        let bare = art.scene(&[route], false);
        let (a, b) = (with(1), with(2));
        assert_ne!(a, b, "another frame's flips make another picture");
        let inside = |i: usize| {
            let (x, y) = ((i as u32 % WIDTH) as i32, (i as u32 / WIDTH) as i32);
            (16..224).contains(&x) && (8..104).contains(&y)
        };
        // the frame is over the static where it has bars: compare only the pixels the frame leaves open
        let (_, _, frame) = art.frame();
        let (mut open_pixels, mut differ) = (0, 0);
        for (i, (p, q)) in bare.chunks(4).zip(a.chunks(4)).enumerate() {
            let open = frame[i * 4 + 3] == 0;
            if !inside(i) {
                assert_eq!(p, q, "pixel {i} is outside the static's rectangle");
            } else if open {
                open_pixels += 1;
                differ += usize::from(q[..3] != p[..3]);
            }
        }
        assert!(open_pixels > 1000 && differ * 10 > open_pixels * 9, "the static (opaque, no clear pixel) replaces the route inside the open screen: {differ} of {open_pixels}");
        // a flipped tile is the mirror of the unflipped one
        let (t, h) = (art.noise_tile(false, false), art.noise_tile(true, false));
        assert!((0..8).all(|y| (0..8).all(|x| t[(y * 8 + x) * 4..][..4] == h[(y * 8 + 7 - x) * 4..][..4])));
    }
}
