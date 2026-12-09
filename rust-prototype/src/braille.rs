//! The braille window's text (FireRed's `.braille` strings and FONT_BRAILLE).
//!
//! The build turns a `.braille "UP$"` string into one code per letter (tools/preproc/asm_file.cpp ReadBraille): the code is the
//! six dots of the cell (include/characters.h BRAILLE_CHAR_*: bit 0 dot 1, bit 1 dot 4, bit 2 dot 2, bit 3 dot 5, bit 4 dot 3,
//! bit 5 dot 6), a number gets the number sign first and ends at a space, `\n` is a new line and `$` ends the string. The font
//! draws each code as one 16 pixel wide glyph (GetGlyphWidth_Braille), so the width ScrCmd_getbraillestringwidth writes is 16 a
//! cell of the widest line. The importer keeps the strings as the letters they were written with; this reads them as the build does.

/// BRAILLE_CHAR_NUMBER.
const NUMBER: u8 = 0x3A;
/// GetGlyphWidth_Braille.
pub const CELL_WIDTH: u16 = 16;

/// The cell of a letter (the build's `encoding` table), or None for one the build refuses.
fn cell(c: char) -> Option<u8> {
    Some(match c.to_ascii_uppercase() {
        'A' | '1' => 0x01,
        'B' | '2' => 0x05,
        'C' | '3' => 0x03,
        'D' | '4' => 0x0B,
        'E' | '5' => 0x09,
        'F' | '6' => 0x07,
        'G' | '7' => 0x0F,
        'H' | '8' => 0x0D,
        'I' | '9' => 0x06,
        'J' | '0' => 0x0E,
        'K' => 0x11,
        'L' => 0x15,
        'M' => 0x13,
        'N' => 0x1B,
        'O' => 0x19,
        'P' => 0x17,
        'Q' => 0x1F,
        'R' => 0x1D,
        'S' => 0x16,
        'T' => 0x1E,
        'U' => 0x31,
        'V' => 0x35,
        'W' => 0x2E,
        'X' => 0x33,
        'Y' => 0x3B,
        'Z' => 0x39,
        ' ' => 0x00,
        ',' => 0x04,
        '.' => 0x2C,
        '?' => 0x34,
        '!' => 0x1C,
        ':' => 0x0C,
        ';' => 0x14,
        '-' => 0x30,
        '/' => 0x12,
        '(' | ')' => 0x3C,
        '\'' => 0x10,
        '#' => NUMBER,
        _ => return None,
    })
}

/// The lines of cells a `.braille` string is, up to its `$` (a `\n`, written as the two characters, starts the next line).
pub fn encode(raw: &str) -> Result<Vec<Vec<u8>>, String> {
    let mut lines = vec![Vec::new()];
    let mut in_number = false;
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '$' {
            break;
        }
        if c == '\\' && chars.peek() == Some(&'n') {
            chars.next();
            lines.push(Vec::new());
            continue;
        }
        if c == '\n' {
            lines.push(Vec::new());
            continue;
        }
        let code = cell(c).ok_or_else(|| format!("The character {c:?} is not valid in a braille string"))?;
        let line = lines.last_mut().expect("a line");
        if !in_number && c.is_ascii_digit() {
            in_number = true;
            line.push(NUMBER);
        } else if in_number && code == 0 {
            in_number = false;
        }
        line.push(code);
    }
    Ok(lines)
}

/// The words a braille string was written with, a line each (the build's `.braille` letters up to `$`, its `\n` the line breaks):
/// what BRAILLE READING shows under the dots (core::Rules::braille_reading).
pub fn reading(raw: &str) -> Vec<String> {
    raw.split('$').next().unwrap_or_default().split("\\n").map(str::to_string).collect()
}

/// GetStringWidth(FONT_BRAILLE, ...): the width of the widest line.
pub fn width(lines: &[Vec<u8>]) -> u16 {
    lines.iter().map(|l| l.len() as u16 * CELL_WIDTH).max().unwrap_or(0)
}

/// The first of the private-use characters a dialogue page of braille cells is written in (one character a cell, the cell's code added;
/// a line break between lines). The page is only the carrier: the box draws the cells from FireRed's font picture (`Font`), never
/// from a font of the system.
const PAGE_BASE: u32 = 0xE100;

/// The page a dialogue shows for these lines of cells.
pub fn page(lines: &[Vec<u8>]) -> String {
    lines
        .iter()
        .map(|line| line.iter().map(|&c| char::from_u32(PAGE_BASE + u32::from(c)).unwrap_or_else(|| panic!("braille cell {c:#x} has no page character"))).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The cells of a page made by `page`, None for any other text.
pub fn cells_of(page: &str) -> Option<Vec<Vec<u8>>> {
    let braille = |c: char| (PAGE_BASE..PAGE_BASE + 0x40).contains(&(c as u32));
    if page.is_empty() || !page.chars().all(|c| c == '\n' || braille(c)) || !page.chars().any(braille) {
        return None;
    }
    Some(page.split('\n').map(|line| line.chars().map(|c| (c as u32 - PAGE_BASE) as u8).collect()).collect())
}

/// FireRed's braille font and text cursor as the importer made them (data/braille.json): the pictures the window draws.
#[derive(serde::Deserialize)]
pub struct Font {
    glyphs: Vec<Vec<String>>,
    font_colors: [[u8; 3]; 3],
    cursor: Vec<String>,
    cursor_colors: std::collections::BTreeMap<String, [u8; 3]>,
    cursor_bob: Vec<u8>,
    cursor_frames: u32,
}

/// The line spacing of FONT_BRAILLE (new_menu_helpers.c) and its glyph height.
const LINE_SPACING: usize = 2;
const GLYPH: usize = 16;

impl Font {
    pub fn source() -> Self {
        serde_json::from_str(include_str!(concat!(env!("FR3D_DATA_DIR"), "/braille.json"))).expect("Original braille font")
    }

    /// The picture of the lines: RGBA, 16 pixels a cell and 16 a line with 2 between lines; a glyph's pixel 1 is the text colour, 2 the
    /// shadow, 3 the window's own, 0 nothing (DecompressGlyph_Braille and the printer's colours).
    pub fn picture(&self, lines: &[Vec<u8>]) -> (u32, u32, Vec<u8>) {
        let w = lines.iter().map(Vec::len).max().unwrap_or(0) * GLYPH;
        let h = lines.len() * GLYPH + lines.len().saturating_sub(1) * LINE_SPACING;
        let mut rgba = vec![0u8; w * h * 4];
        for (row, line) in lines.iter().enumerate() {
            for (col, &code) in line.iter().enumerate() {
                let glyph = self.glyphs.get(usize::from(code)).unwrap_or_else(|| panic!("braille cell {code:#x} has no glyph in the imported font ({} glyphs)", self.glyphs.len()));
                for (y, pixels) in glyph.iter().enumerate() {
                    for (x, p) in pixels.bytes().enumerate() {
                        // DecompressGlyph_Braille's colour indices: 0 is clear, 1 to 3 the printer's colours; any other is a fault of the import.
                        let d = (p as char).to_digit(10).filter(|&d| d <= 3).unwrap_or_else(|| panic!("braille glyph {code:#x}: pixel {p:?} is no colour index"));
                        if d == 0 {
                            continue;
                        }
                        let color = &self.font_colors[d as usize - 1];
                        let at = ((row * (GLYPH + LINE_SPACING) + y) * w + col * GLYPH + x) * 4;
                        rgba[at..at + 3].copy_from_slice(color);
                        rgba[at + 3] = 255;
                    }
                }
            }
        }
        (w as u32, h as u32, rgba)
    }

    /// The text cursor's sprite (16 by 16, RGBA).
    pub fn cursor_picture(&self) -> (u32, u32, Vec<u8>) {
        let mut rgba = vec![0u8; GLYPH * GLYPH * 4];
        for (y, pixels) in self.cursor.iter().enumerate() {
            for (x, p) in pixels.bytes().enumerate() {
                if let Some(color) = self.cursor_colors.get(&(p as char).to_string()) {
                    let at = (y * GLYPH + x) * 4;
                    rgba[at..at + 3].copy_from_slice(color);
                    rgba[at + 3] = 255;
                }
            }
        }
        (GLYPH as u32, GLYPH as u32, rgba)
    }

    /// SpriteCB_TextCursor: how far the cursor is down (0, 1, 2, 1) after `frames` of the game's 60 a second.
    pub fn cursor_bob(&self, frames: u32) -> u8 {
        self.cursor_bob[(frames / self.cursor_frames) as usize % self.cursor_bob.len()]
    }
}

/// Where the cursor sprite's top left stands against the braille text's own origin, in game pixels, for the screen point BrailleCursorToggle
/// was given (x = VAR_0x8004 + 27, field_specials.c 2484-2492; y = VAR_0x8005, set by the sign's script: 130 on the Ruby Path).
/// CreateTextCursorSprite (text.c 1313-1323) centres the 16 x 16 sprite (gOamData_AffineOff_ObjNormal_16x16) at (x + 3, y + 4), so its top
/// left is (x - 5, y - 4) on the screen; the dialogue window stands at (16, 120) (new_menu_helpers.c sStandardTextBox_WindowTemplates:
/// tilemapLeft 2, tilemapTop 15, 8 pixels a tile) and ScrCmd_braillemessage prints the text at (0, 1) in it (scrcmd.c 1558-1568). So the
/// cursor's top left is (x - 21, y - 125) from the text's origin.
pub fn cursor_in_window(x: u16, y: u16) -> (f32, f32) {
    (f32::from(x) - 21., f32::from(y) - 125.)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The build's own examples: a letter is its cell, a number has the number sign first and ends at a space, a line break
    /// starts a line, and the width is 16 a cell of the widest line.
    #[test]
    fn strings_read_as_the_build_reads_them() {
        assert_eq!(encode("UP$").unwrap(), vec![vec![0x31, 0x17]]);
        assert_eq!(encode("A 12 B$").unwrap(), vec![vec![0x01, 0x00, NUMBER, 0x01, 0x05, 0x00, 0x05]]);
        let two = encode("AB\nC$").unwrap();
        assert_eq!(two, vec![vec![0x01, 0x05], vec![0x03]]);
        assert_eq!(width(&two), 32);
        assert!(encode("A_$").is_err());
    }
    /// The cursor's top left from the text's origin (CreateTextCursorSprite at the screen point BrailleCursorToggle gives): on the Ruby Path
    /// (VAR_0x8005 130) after a text of 4 cells (64 wide) it stands 6 right of the text's end and 5 down.
    #[test]
    fn the_cursor_stands_where_firered_puts_its_sprite() {
        let lines = encode("DOWN$").unwrap();
        assert_eq!(width(&lines), 64);
        assert_eq!(cursor_in_window(width(&lines) + 27, 130), (70., 5.));
    }

    /// FireRed's own picture of the font is what is drawn: A's first dot (the top left 3 by 3 block) is the text colour, and its five
    /// empty places the shadow's, as the glyph's pixels say; a line is 16 pixels a cell and a cell's picture is clear outside its glyph.
    #[test]
    fn the_cells_are_drawn_from_the_font_picture() {
        let font = Font::source();
        let (w, h, rgba) = font.picture(&encode("A$").unwrap());
        assert_eq!((w, h), (16, 16));
        let at = |x: usize, y: usize| &rgba[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4];
        assert_eq!(at(1, 1), &[98, 98, 98, 255], "dot 1 is the text colour");
        assert_eq!(at(7, 1), &[213, 213, 205, 255], "dot 4 is not there: the shadow colour");
        assert_eq!(at(12, 1)[3], 0, "outside the glyph nothing is drawn");
        let (w, h, _) = font.picture(&encode("AB\nC$").unwrap());
        assert_eq!((w, h), (32, 16 + 2 + 16));
        let (cw, ch, cursor) = font.cursor_picture();
        assert_eq!((cw, ch), (16, 16));
        assert!(cursor.chunks(4).any(|p| p == [230, 8, 8, 255]), "the cursor is the red arrow");
        assert_eq!([font.cursor_bob(0), font.cursor_bob(9), font.cursor_bob(18), font.cursor_bob(27), font.cursor_bob(36)], [0, 1, 2, 1, 0]);
    }

    /// A page of cells reads back as the cells it was made from, and no other text is one.
    #[test]
    fn a_page_carries_its_cells() {
        let lines = encode("AB\nC$").unwrap();
        assert_eq!(cells_of(&page(&lines)), Some(lines));
        assert_eq!(cells_of("UP"), None);
        assert_eq!(cells_of(""), None);
    }
}
