//! Setup's words in FireRed's own lettering (owner 12-25, D-1791): the normal font's glyphs, read from the player's own game file once
//! it is verified, and made into a font in memory, each lit pixel a square. Nothing of the game's art ships: before the file is read the
//! window keeps its own font. The six signs a path or file name needs and FireRed has none of (* [ ] \\ _ |) are our own drawing in the
//! same cell (`OWN`). The rarer signs a Windows name may hold
//! (# $ @ ^ ` { } ~) are drawn by the window's own font.

/// The first widths of `sFontNormalLatinGlyphWidths` (pokefirered src/text.c): how the font is found in a game file of either revision.
/// Its glyphs lie right before them.
const WIDTHS_START: [u8; 64] = [
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
    8, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
    6, 6, 6, 6, 6, 8, 6, 6, 6, 6, 6, 6, 9, 8, 8, 6,
    6, 6, 6, 6, 10, 8, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6,
];
/// 512 glyphs of 16 by 16 pixels at 2 bits.
const GLYPHS: usize = 512 * 64;
/// FireRed's charmap.txt: each character and the glyph it is drawn with.
const CHARS: [(char, u8); 141] = [
    (' ', 0x00), ('!', 0xAB), ('"', 0xB2), ('%', 0x5B), ('&', 0x2D), ('\'', 0xB4), ('(', 0x5C), (')', 0x5D),
    ('+', 0x2E), (',', 0xB8), ('-', 0xAE), ('.', 0xAD), ('/', 0xBA), ('0', 0xA1), ('1', 0xA2), ('2', 0xA3),
    ('3', 0xA4), ('4', 0xA5), ('5', 0xA6), ('6', 0xA7), ('7', 0xA8), ('8', 0xA9), ('9', 0xAA), (':', 0xF0),
    (';', 0x36), ('<', 0x85), ('=', 0x35), ('>', 0x86), ('?', 0xAC), ('A', 0xBB), ('B', 0xBC), ('C', 0xBD),
    ('D', 0xBE), ('E', 0xBF), ('F', 0xC0), ('G', 0xC1), ('H', 0xC2), ('I', 0xC3), ('J', 0xC4), ('K', 0xC5),
    ('L', 0xC6), ('M', 0xC7), ('N', 0xC8), ('O', 0xC9), ('P', 0xCA), ('Q', 0xCB), ('R', 0xCC), ('S', 0xCD),
    ('T', 0xCE), ('U', 0xCF), ('V', 0xD0), ('W', 0xD1), ('X', 0xD2), ('Y', 0xD3), ('Z', 0xD4), ('a', 0xD5),
    ('b', 0xD6), ('c', 0xD7), ('d', 0xD8), ('e', 0xD9), ('f', 0xDA), ('g', 0xDB), ('h', 0xDC), ('i', 0xDD),
    ('j', 0xDE), ('k', 0xDF), ('l', 0xE0), ('m', 0xE1), ('n', 0xE2), ('o', 0xE3), ('p', 0xE4), ('q', 0xE5),
    ('r', 0xE6), ('s', 0xE7), ('t', 0xE8), ('u', 0xE9), ('v', 0xEA), ('w', 0xEB), ('x', 0xEC), ('y', 0xED),
    ('z', 0xEE), ('¡', 0x52), ('¥', 0xB7), ('ª', 0x2B), ('·', 0xAF), ('º', 0x2A), ('¿', 0x51), ('À', 0x01),
    ('Á', 0x02), ('Â', 0x03), ('Ä', 0xF1), ('Ç', 0x04), ('È', 0x05), ('É', 0x06), ('Ê', 0x07), ('Ë', 0x08),
    ('Ì', 0x09), ('Í', 0x5A), ('Î', 0x0B), ('Ï', 0x0C), ('Ñ', 0x14), ('Ò', 0x0D), ('Ó', 0x0E), ('Ô', 0x0F),
    ('Ö', 0xF2), ('×', 0xB9), ('Ù', 0x11), ('Ú', 0x12), ('Û', 0x13), ('Ü', 0xF3), ('ß', 0x15), ('à', 0x16),
    ('á', 0x17), ('â', 0x68), ('ä', 0xF4), ('ç', 0x19), ('è', 0x1A), ('é', 0x1B), ('ê', 0x1C), ('ë', 0x1D),
    ('ì', 0x1E), ('í', 0x6F), ('î', 0x20), ('ï', 0x21), ('ñ', 0x29), ('ò', 0x22), ('ó', 0x23), ('ô', 0x24),
    ('ö', 0xF5), ('ù', 0x26), ('ú', 0x27), ('û', 0x28), ('ü', 0xF6), ('Œ', 0x10), ('œ', 0x25), ('‘', 0xB3),
    ('’', 0xB4), ('“', 0xB1), ('”', 0xB2), ('‥', 0xB0), ('…', 0xB0),
];
/// Our own six signs, in FireRed's cell: each sign, the glyph row its drawing starts on (capitals stand on rows 3 to 10) and its
/// rows, one pixel strokes as FireRed's. Each advances one pixel past its drawing.
const OWN: [(char, i16, &[&str]); 6] = [
    ('*', 3, &["..#..", "#.#.#", ".###.", "#.#.#", "..#.."]),
    ('[', 2, &["###", "#..", "#..", "#..", "#..", "#..", "#..", "#..", "#..", "###"]),
    ('\\', 2, &["#....", "#....", ".#...", ".#...", "..#..", "..#..", "...#.", "...#.", "....#", "....#"]),
    (']', 2, &["###", "..#", "..#", "..#", "..#", "..#", "..#", "..#", "..#", "###"]),
    ('_', 11, &["#####"]),
    ('|', 2, &["#", "#", "#", "#", "#", "#", "#", "#", "#", "#"]),
];

/// An own sign's width in pixels and its ink as `runs` gives a glyph's.
fn drawn(top: i16, rows: &[&str]) -> (u8, Vec<(i16, i16, i16)>) {
    let mut out = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        let ink: Vec<bool> = row.chars().map(|c| c == '#').collect();
        let mut x = 0;
        while x < ink.len() {
            let from = x;
            while x < ink.len() && ink[x] {
                x += 1;
            }
            if x > from {
                out.push((top + y as i16, from as i16, x as i16));
            }
            x += 1;
        }
    }
    (rows[0].len() as u8 + 1, out)
}

/// Font units to a pixel; the em is a glyph cell of 16.
const PIXEL: i16 = 64;
/// The glyph row under the letters: rows 0 to 10 stand above the line, 11 to 13 below it.
const BASE: i16 = 11;
/// The line's metrics in font units: as tall as the cell's 14 rows, and split so that a sign from the next font (Poppins: ascent 1.05,
/// descent 0.35, gap 0.1) stands on the same baseline: egui centres the two faces' heights on each other, so ascent less descent must
/// be 0.6 of the em here too.
const ASCENT: i32 = 755;
const DESCENT: i32 = 141;
/// The 2-bit value of a glyph's ink; 2 is its shadow, 3 its ground.
const INK: u16 = 1;

/// The font of the player's game file, read and made on a thread of its own (the window opens no player's file itself: a file on a dead
/// drive holds whoever opens it). `wake` is called once the answer is there.
pub fn read_aside(path: std::path::PathBuf, wake: impl FnOnce() + Send + 'static) -> std::sync::mpsc::Receiver<Option<Vec<u8>>> {
    let (say, hear) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = say.send(std::fs::read(path).ok().and_then(|bytes| from_game(&bytes)));
        wake();
    });
    hear
}

/// The font made from a game file's bytes; None where the file holds no such font.
pub fn from_game(rom: &[u8]) -> Option<Vec<u8>> {
    let widths = (GLYPHS..rom.len().saturating_sub(512)).find(|&at| rom[at..at + WIDTHS_START.len()] == WIDTHS_START)?;
    Some(font(&rom[widths - GLYPHS..widths], &rom[widths..widths + 512]))
}

/// The ink of glyph `id` as runs (row, first column, one past the last) within its width.
fn runs(glyphs: &[u8], id: usize, width: u8) -> Vec<(i16, i16, i16)> {
    let tiles = &glyphs[id * 64..id * 64 + 64];
    let ink = |x: usize, y: usize| {
        let row = (y / 8 * 2 + x / 8) * 16 + y % 8 * 2;
        (u16::from_le_bytes([tiles[row], tiles[row + 1]]) >> (14 - 2 * (x % 8))) & 3 == INK
    };
    let width = usize::from(width).min(16);
    let mut out = Vec::new();
    for y in 0..16 {
        let mut x = 0;
        while x < width {
            let from = x;
            while x < width && ink(x, y) {
                x += 1;
            }
            if x > from {
                out.push((y as i16, from as i16, x as i16));
            }
            x += 1;
        }
    }
    out
}

fn be16(out: &mut Vec<u8>, values: &[i32]) {
    for v in values {
        out.extend_from_slice(&(*v as u16).to_be_bytes());
    }
}

fn be32(out: &mut Vec<u8>, values: &[u32]) {
    for v in values {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

/// One glyph's outline: a clockwise square for each run of ink. Nothing for a glyph with none.
fn outline(runs: &[(i16, i16, i16)]) -> Vec<u8> {
    let mut points = Vec::new();
    for &(row, from, to) in runs {
        let (top, bottom) = ((BASE - row) * PIXEL, (BASE - row - 1) * PIXEL);
        let (left, right) = (from * PIXEL, to * PIXEL);
        points.extend([(left, bottom), (left, top), (right, top), (right, bottom)]);
    }
    let mut out = Vec::new();
    if points.is_empty() {
        return out;
    }
    let (xs, ys) = (points.iter().map(|p| p.0), points.iter().map(|p| p.1));
    be16(&mut out, &[runs.len() as i32, xs.clone().min().unwrap().into(), ys.clone().min().unwrap().into(), xs.max().unwrap().into(), ys.max().unwrap().into()]);
    be16(&mut out, &(0..runs.len()).map(|n| n as i32 * 4 + 3).collect::<Vec<_>>());
    be16(&mut out, &[0]);
    out.extend(std::iter::repeat(1u8).take(points.len()));
    let mut last = 0;
    for &(x, _) in &points {
        be16(&mut out, &[i32::from(x - last)]);
        last = x;
    }
    last = 0;
    for &(_, y) in &points {
        be16(&mut out, &[i32::from(y - last)]);
        last = y;
    }
    out.resize(out.len().next_multiple_of(4), 0);
    out
}

/// A TrueType file of `CHARS` and `OWN`: glyph 0 is the empty one, glyph n + 1 is the n-th sign in code point order (the `cmap`'s).
fn font(glyphs: &[u8], widths: &[u8]) -> Vec<u8> {
    let mut signs: Vec<(char, u8, Vec<(i16, i16, i16)>)> = CHARS
        .iter()
        .map(|&(c, id)| {
            let width = widths[usize::from(id)];
            (c, width, runs(glyphs, usize::from(id), width))
        })
        .chain(OWN.iter().map(|&(c, top, rows)| {
            let (width, runs) = drawn(top, rows);
            (c, width, runs)
        }))
        .collect();
    signs.sort_by_key(|s| s.0);
    let count = signs.len() + 1;
    let (mut glyf, mut loca, mut hmtx) = (Vec::new(), Vec::new(), Vec::new());
    be32(&mut loca, &[0, 0]);
    be16(&mut hmtx, &[6 * i32::from(PIXEL), 0]);
    let mut widest = 6;
    for (_, width, runs) in &signs {
        let width = *width;
        widest = widest.max(width);
        let bearing = runs.iter().map(|r| r.1).min().unwrap_or(0) * PIXEL;
        glyf.extend(outline(runs));
        be32(&mut loca, &[glyf.len() as u32]);
        be16(&mut hmtx, &[i32::from(width) * i32::from(PIXEL), bearing.into()]);
    }
    let (p, ascent, descent) = (i32::from(PIXEL), ASCENT, DESCENT);
    let mut head = Vec::new();
    be32(&mut head, &[0x0001_0000, 0x0001_0000, 0, 0x5F0F_3CF5]);
    be16(&mut head, &[3, 16 * p]);
    head.extend([0u8; 16]);
    be16(&mut head, &[0, -descent, 16 * p, ascent, 0, 8, 2, 1, 0]);
    let mut hhea = Vec::new();
    be32(&mut hhea, &[0x0001_0000]);
    be16(&mut hhea, &[ascent, -descent, 0, i32::from(widest) * p, 0, 0, 16 * p, 1, 0, 0, 0, 0, 0, 0, 0, count as i32]);
    let mut maxp = Vec::new();
    be32(&mut maxp, &[0x0001_0000]);
    be16(&mut maxp, &[count as i32, 512, 128, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0]);
    // cmap, format 4: a segment a character, then the closing one.
    let segments = signs.len() + 1;
    let pow = 1usize << segments.ilog2();
    let mut cmap = Vec::new();
    be16(&mut cmap, &[0, 1, 3, 1]);
    be32(&mut cmap, &[12]);
    be16(&mut cmap, &[4, 16 + 8 * segments as i32, 0, 2 * segments as i32, 2 * pow as i32, segments.ilog2() as i32, 2 * (segments - pow) as i32]);
    let codes: Vec<i32> = signs.iter().map(|c| c.0 as i32).chain([0xFFFF]).collect();
    be16(&mut cmap, &codes);
    be16(&mut cmap, &[0]);
    be16(&mut cmap, &codes);
    be16(&mut cmap, &codes.iter().enumerate().map(|(n, &c)| if c == 0xFFFF { 1 } else { n as i32 + 1 - c }).collect::<Vec<_>>());
    be16(&mut cmap, &vec![0; segments]);
    let mut name = Vec::new();
    be16(&mut name, &[0, 0, 6]);
    let mut post = Vec::new();
    be32(&mut post, &[0x0003_0000, 0]);
    post.extend([0u8; 24]);
    let tables: [(&[u8; 4], Vec<u8>); 9] = [(b"cmap", cmap), (b"glyf", glyf), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx), (b"loca", loca), (b"maxp", maxp), (b"name", name), (b"post", post)];
    let mut out = Vec::new();
    be32(&mut out, &[0x0001_0000]);
    be16(&mut out, &[9, 128, 3, 16]);
    let mut at = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend_from_slice(*tag);
        be32(&mut out, &[0, at as u32, data.len() as u32]);
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use eframe::egui;

    /// A made-up game file: every glyph one inked column as tall as a capital, every width `wide` but the table's first 64, after `lead` bytes.
    pub(crate) fn made_up(lead: usize, wide: u8) -> Vec<u8> {
        let mut glyph = [0xFFu8; 64];
        for y in 0..11 {
            let row = (y / 8 * 2) * 16 + y % 8 * 2;
            // The leftmost pixel is the top two bits of the second byte: ink, the rest ground.
            glyph[row + 1] = 0x7F;
        }
        let mut rom = vec![0u8; lead];
        for _ in 0..512 {
            rom.extend_from_slice(&glyph);
        }
        rom.extend_from_slice(&WIDTHS_START);
        rom.extend(vec![wide; 512 - WIDTHS_START.len() + 600]);
        rom
    }

    #[test]
    fn a_game_file_s_lettering_is_read_aside_and_announced() {
        let file = std::env::temp_dir().join(format!("fr3d-frfont-{}.gba", std::process::id()));
        std::fs::write(&file, made_up(64, 7)).unwrap();
        let (woke, waking) = std::sync::mpsc::channel();
        let hear = super::read_aside(file.clone(), move || woke.send(()).unwrap());
        waking.recv_timeout(std::time::Duration::from_secs(20)).expect("woken");
        assert_eq!(hear.try_recv().expect("the answer is there when woken"), super::from_game(&made_up(64, 7)));
        assert!(super::from_game(&made_up(64, 7)).is_some());
        let gone = super::read_aside(file.with_extension("none"), || {});
        assert_eq!(gone.recv_timeout(std::time::Duration::from_secs(20)), Ok(None));
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn the_font_is_found_by_its_widths_and_a_file_without_them_has_none() {
        assert!(from_game(&vec![0u8; 100_000]).is_none());
        assert!(from_game(&made_up(1000, 6)).is_some());
    }

    /// A sign FireRed lacks, drawn by Poppins inside a FireRed line, stands on the line's own baseline at both sizes (at x2 it stood
    /// 2 pixels low: 0.05 of the size).
    #[test]
    fn a_fallback_sign_stands_on_the_firered_line_s_baseline() {
        let ttf = from_game(&made_up(64, 6)).unwrap();
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::ui::fonts(Some(ttf)));
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            for size in [16.0_f32, 32.0] {
                let galley = ui.painter().layout_no_wrap("A#@{}~^".into(), egui::FontId::proportional(size), egui::Color32::BLACK);
                let glyphs = &galley.rows[0].glyphs;
                // '#' from Poppins: its drawn foot (where egui puts the glyph, the tweak's shift included) on FireRed's baseline
                // (pos.y), and no taller than FireRed's capitals (half the size).
                let sign = &glyphs[1];
                let off = sign.pos.y + sign.uv_rect.offset.y + sign.uv_rect.size.y - glyphs[0].pos.y;
                assert!(off.abs() <= 1.0, "size {size}: '#' stands {off} pixels off FireRed's baseline");
                assert!(sign.uv_rect.size.y <= size * 0.5 + 1.5, "size {size}: '#' is {} tall", sign.uv_rect.size.y);
            }
        });
    }

    #[test]
    fn egui_draws_the_made_font_at_its_widths_and_our_six_signs_and_falls_back_for_others() {
        let ttf = from_game(&made_up(64, 6)).unwrap();
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("firered".into(), std::sync::Arc::new(egui::FontData::from_owned(ttf)));
        fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "firered".into());
        ctx.set_fonts(fonts);
        let mut wide = 0.0;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            // "Ab" at 16 points is two glyphs of 6 pixels; our own six have their drawing's width and a pixel; "#" comes from the next font.
            let of = |t: &str| ui.painter().layout_no_wrap(t.into(), egui::FontId::proportional(16.0), egui::Color32::BLACK).size().x;
            for (sign, width) in [("*", 6.0), ("[", 4.0), ("]", 4.0), ("\\", 6.0), ("_", 6.0), ("|", 2.0)] {
                assert!((of(sign) - width).abs() < 0.5, "{sign}: {} for {width}", of(sign));
            }
            wide = ui.painter().layout_no_wrap("Ab".into(), egui::FontId::proportional(16.0), egui::Color32::BLACK).size().x;
            assert!(of("#") > 0.0);
        });
        assert!((wide - 12.0).abs() < 1.0, "{wide}");
    }
}
