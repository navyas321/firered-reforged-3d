//! The slot machine's screen as the GBA puts it together (src/slot_machine.c, SlotsTask_GraphicsInit and its tasks), from the pictures
//! Setup reads out of the player's own FireRed file (tools/import_battle_art.py, assets/battle/slot_machine.json). No drawing API:
//! `render` makes the 240 by 160 picture, one RGBA pixel each, the way the GBA's picture unit does for this screen:
//! - BG2 (priority 2), the machine: a 32 by 20 tilemap of the background's tiles, five palettes; the three reel buttons' tiles are the
//!   pressed ones while a reel was stopped; the lines' tiles take the palette of the bet (5) or of a win (6, flashing);
//! - the reels, sprites of priority 3 (so they show only where BG2 is clear: the machine's window), five 32 by 32 symbols to a reel at
//!   x 80, 120 and 160, 24 pixels apart, each moved down 8 pixels for each of the three steps the reel turns between two symbols; the
//!   HBlank squeezes them by line (sReelIconAffineParams) and darkens them (sReelIconBldY), which gives the drum its curve;
//! - the digits (the coins and the payout, four each) and the two CLEFAIRY, sprites of priority 1, over the machine;
//! - BG1 (priority 0), the COMBOS window: slid in from the left over `help` sixteenth steps (SlotsTask_ShowHelp: the window is
//!   `16 * help` pixels wide and the picture moves with it).
//! The words FireRed prints on BG0 (the controls line, the questions) are not here: the screen draws them with the game's own parts.
use crate::slots::Clefairy;
use serde::Deserialize;
use std::path::Path;

pub const W: usize = 240;
pub const H: usize = 160;
/// The reel symbols of `slots` (ICON_7 to ICON_SHELLDER) as the importer names them.
pub const ICON_NAMES: [&str; 7] = ["7", "rocket", "pikachu", "psyduck", "cherries", "magnemite", "shellder"];
/// The backdrop: SetBackdropColor(RGB(30, 30, 31)).
const BACKDROP: u16 = 30 | (30 << 5) | (31 << 10);
/// The tile numbers the pressed reel buttons are loaded at (DecompressAndCopyTileDataToVram(2, sButtonPressed_Tiles, 0, 0xC0)).
const BUTTON_TILE: usize = 0xC0;
/// sReelButtonMapTileIdxs: the four map entries of each reel's button.
pub const REEL_BUTTONS: [[usize; 4]; 3] = [[0x229, 0x22a, 0x249, 0x24a], [0x22e, 0x22f, 0x24e, 0x24f], [0x233, 0x234, 0x253, 0x254]];
/// PALSLOT_LINE_NORMAL, _BET and _MATCH.
const PAL_NORMAL: u16 = 4;
const PAL_BET: u16 = 5;
const PAL_MATCH: u16 = 6;
/// sWinningLineFlashPalIdxs: the two colours of the match palette the flash leaves bright.
const BRIGHT: [usize; 2] = [2, 4];
/// The reel window's first scan line (HBlankCB_SlotMachine reads REG_VCOUNT - 0x2B) and its length.
const WINDOW_TOP: usize = 0x2B;
const WINDOW_LINES: usize = 0x54;

/// sReelIconAffineParams: the reel sprites' horizontal squeeze (affine PA, 0x100 is none) the HBlank sets for each line of the reel window.
pub const REEL_AFFINE_PA: [u16; 96] = [0x0120, 0x011f, 0x011e, 0x011d, 0x011c, 0x011b, 0x011a, 0x0119, 0x0118, 0x0117, 0x0116, 0x0115, 0x0114, 0x0113, 0x0112, 0x0111, 0x0110, 0x010f, 0x010e, 0x010d, 0x010c, 0x010b, 0x010a, 0x0109, 0x0108, 0x0107, 0x0106, 0x0105, 0x0104, 0x0103, 0x0102, 0x0101, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0100, 0x0101, 0x0102, 0x0103, 0x0104, 0x0105, 0x0106, 0x0107, 0x0108, 0x0109, 0x010a, 0x010b, 0x010c, 0x010d, 0x010e, 0x010f, 0x0110, 0x0111, 0x0112, 0x0113, 0x0114, 0x0115, 0x0116, 0x0117, 0x0118, 0x0119, 0x011a, 0x011b, 0x011c, 0x011d, 0x011e, 0x011f, 0x0120];
/// sReelIconBldY: how dark (0 to 16) the sprites are on each line of the reel window.
pub const REEL_BLD_Y: [u8; 96] = [0x10, 0x10, 0x10, 0x10, 0x0f, 0x0e, 0x0d, 0x0d, 0x0c, 0x0b, 0x0a, 0x0a, 0x09, 0x08, 0x07, 0x07, 0x06, 0x05, 0x04, 0x04, 0x03, 0x02, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x03, 0x04, 0x05, 0x06, 0x06, 0x07, 0x08, 0x09, 0x09, 0x0a, 0x0b, 0x0c, 0x0c, 0x0d, 0x0e, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f];
/// sLineTiles_TLBR: the background tilemap entries of the top left to bottom right line.
pub const LINE_TLBR: [u16; 20] = [0x00a4, 0x00a5, 0x00a6, 0x00c4, 0x00c5, 0x00c6, 0x00c7, 0x00e7, 0x012c, 0x014c, 0x0191, 0x01b1, 0x01f6, 0x0216, 0x0217, 0x0218, 0x0219, 0x0237, 0x0238, 0x0239];
/// sLineTiles_TopRow: the background tilemap entries of the top row line.
pub const LINE_TOP: [u16; 22] = [0x00e4, 0x00e5, 0x00e6, 0x00f7, 0x00f8, 0x00f9, 0x0104, 0x0105, 0x0106, 0x0107, 0x010c, 0x0111, 0x0116, 0x0117, 0x0118, 0x0119, 0x0124, 0x0125, 0x0126, 0x0137, 0x0138, 0x0139];
/// sLineTiles_MiddleRow: the background tilemap entries of the middle row line.
pub const LINE_MIDDLE: [u16; 22] = [0x0144, 0x0145, 0x0146, 0x0157, 0x0158, 0x0159, 0x0164, 0x0165, 0x0166, 0x0167, 0x016c, 0x0171, 0x0176, 0x0177, 0x0178, 0x0179, 0x0184, 0x0185, 0x0186, 0x0197, 0x0198, 0x0199];
/// sLineTiles_BottomRow: the background tilemap entries of the bottom row line.
pub const LINE_BOTTOM: [u16; 22] = [0x01a4, 0x01a5, 0x01a6, 0x01b7, 0x01b8, 0x01b9, 0x01c4, 0x01c5, 0x01c6, 0x01c7, 0x01cc, 0x01d1, 0x01d6, 0x01d7, 0x01d8, 0x01d9, 0x01e4, 0x01e5, 0x01e6, 0x01f7, 0x01f8, 0x01f9];
/// sLineTiles_BLTR: the background tilemap entries of the bottom left to top right line.
pub const LINE_BLTR: [u16; 20] = [0x0204, 0x0205, 0x0206, 0x0224, 0x0225, 0x0226, 0x01e7, 0x0207, 0x018c, 0x01ac, 0x0131, 0x0151, 0x00d6, 0x00f6, 0x00b7, 0x00b8, 0x00b9, 0x00d7, 0x00d8, 0x00d9];

#[derive(Deserialize)]
struct IconFile {
    palette: usize,
    pixels: String,
}
#[derive(Deserialize)]
struct ClefairyFile {
    palette: Vec<u16>,
    frames: Vec<String>,
}
#[derive(Deserialize)]
struct DigitsFile {
    palette: Vec<u16>,
    digits: Vec<String>,
}
#[derive(Deserialize)]
struct BgFile {
    palettes: Vec<Vec<u16>>,
    tiles: Vec<String>,
    tilemap: Vec<u16>,
    match_lines: Vec<u16>,
    payout_lights: Vec<Vec<u16>>,
    button_pressed: Vec<String>,
}
#[derive(Deserialize)]
struct CombosFile {
    palettes: Vec<Vec<u16>>,
    tiles: Vec<String>,
    tilemap: Vec<u16>,
}
#[derive(Deserialize)]
struct File {
    reel_palettes: Vec<Vec<u16>>,
    icons: std::collections::BTreeMap<String, IconFile>,
    clefairy: ClefairyFile,
    digits: DigitsFile,
    bg: BgFile,
    combos: CombosFile,
}

type Palette = [u16; 16];

fn palette(v: &[u16], what: &str) -> Result<Palette, String> {
    <Palette>::try_from(v).map_err(|_| format!("{what}: a palette of {} colours, not 16", v.len()))
}

/// A picture of palette indices: one hex digit a pixel.
fn indices(hex: &str, len: usize, what: &str) -> Result<Vec<u8>, String> {
    if hex.len() != len {
        return Err(format!("{what}: {} pixels, not {len}", hex.len()));
    }
    hex.chars().map(|c| c.to_digit(16).map(|d| d as u8).ok_or_else(|| format!("{what}: '{c}' is no index"))).collect()
}

/// The pictures of FireRed's slot machine, as the player's file has them.
pub struct Art {
    reel_palettes: Vec<Palette>,
    icons: Vec<(usize, Vec<u8>)>,
    clefairy_palette: Palette,
    clefairy: Vec<Vec<u8>>,
    digits_palette: Palette,
    digits: Vec<Vec<u8>>,
    bg_palettes: Vec<Palette>,
    bg_tiles: Vec<Vec<u8>>,
    bg_map: Vec<u16>,
    match_lines: Palette,
    payout_lights: Vec<Palette>,
    buttons: Vec<Vec<u8>>,
    combos_palettes: Vec<Palette>,
    combos_tiles: Vec<Vec<u8>>,
    combos_map: Vec<u16>,
}

impl Art {
    /// The pictures from the importer's file; every symbol the screen draws must be named in it.
    pub fn from_json(text: &str) -> Result<Art, String> {
        let f: File = serde_json::from_str(text).map_err(|e| format!("slot_machine.json: {e}"))?;
        let list = |v: &[String], len: usize, what: &str| -> Result<Vec<Vec<u8>>, String> { v.iter().map(|h| indices(h, len, what)).collect() };
        let pals = |v: &[Vec<u16>], n: usize, what: &str| -> Result<Vec<Palette>, String> {
            if v.len() != n {
                return Err(format!("{what}: {} palettes, not {n}", v.len()));
            }
            v.iter().map(|p| palette(p, what)).collect()
        };
        let mut icons = Vec::new();
        for name in ICON_NAMES {
            let icon = f.icons.get(name).ok_or_else(|| format!("slot_machine.json names no reel symbol {name}"))?;
            icons.push((icon.palette, indices(&icon.pixels, 32 * 32, name)?));
        }
        let clefairy = list(&f.clefairy.frames, 32 * 32, "CLEFAIRY")?;
        let digits = list(&f.digits.digits, 8 * 16, "digits")?;
        if clefairy.len() != 6 || digits.len() != 10 {
            return Err(format!("slot_machine.json has {} CLEFAIRY frames and {} digits", clefairy.len(), digits.len()));
        }
        if f.bg.tilemap.len() != 640 || f.combos.tilemap.len() != 640 {
            return Err("slot_machine.json: a tilemap is not 32 by 20".into());
        }
        let reel_palettes = pals(&f.reel_palettes, 5, "reel palettes")?;
        if icons.iter().any(|(p, _)| *p >= reel_palettes.len()) {
            return Err("slot_machine.json: a reel symbol names a palette that is not there".into());
        }
        Ok(Art {
            reel_palettes,
            icons,
            clefairy_palette: palette(&f.clefairy.palette, "CLEFAIRY")?,
            clefairy,
            digits_palette: palette(&f.digits.palette, "digits")?,
            digits,
            bg_palettes: pals(&f.bg.palettes, 5, "background palettes")?,
            bg_tiles: list(&f.bg.tiles, 64, "background tiles")?,
            bg_map: f.bg.tilemap,
            match_lines: palette(&f.bg.match_lines, "match lines")?,
            payout_lights: pals(&f.bg.payout_lights, 3, "payout lights")?,
            buttons: list(&f.bg.button_pressed, 64, "button tiles")?,
            combos_palettes: pals(&f.combos.palettes, 3, "COMBOS palettes")?,
            combos_tiles: list(&f.combos.tiles, 64, "COMBOS tiles")?,
            combos_map: f.combos.tilemap,
        })
    }
    /// The importer's file in the assets folder (assets/battle/slot_machine.json), or None when Setup has not made it.
    pub fn load(assets: &Path) -> Option<Art> {
        let text = std::fs::read_to_string(assets.join("battle/slot_machine.json")).ok()?;
        match Art::from_json(&text) {
            Ok(art) => Some(art),
            Err(e) => {
                eprintln!("{e}");
                None
            }
        }
    }
}

/// What the machine shows on one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// Each reel's position and its step between two symbols (0 to 2): `slots::Machine::reel_pos` and `reel_subpixel`.
    pub reel_pos: [i16; 3],
    pub reel_sub: [i16; 3],
    pub coins: u16,
    pub payout: u16,
    /// The lines the bet lights, in sLineStateTileIdxs order (top-left to bottom-right, top, middle, bottom, bottom-left to top-right).
    pub lit: [bool; 5],
    /// The lines that won, and the frames the flash has run (None: no flash).
    pub won: [bool; 5],
    pub flash: Option<u32>,
    /// The reel buttons pressed.
    pub pressed: [bool; 3],
    pub clefairy: Clefairy,
    /// The frames since CLEFAIRY's animation started.
    pub clefairy_frames: u32,
    /// How far the COMBOS window is open, in sixteenths (0 shut, 16 whole).
    pub help: u32,
}

/// gSineTable: 256 sine * 256 over a turn.
fn sine(i: usize) -> i32 {
    ((i as f64 * std::f64::consts::TAU / 256.).sin() * 256.).round() as i32
}

/// The 15 bit colour as three five bit channels.
fn channels(c: u16) -> [i32; 3] {
    [i32::from(c & 31), i32::from((c >> 5) & 31), i32::from((c >> 10) & 31)]
}

fn rgba(c: [i32; 3]) -> [u8; 4] {
    let up = |v: i32| (v.clamp(0, 31) * 255 / 31) as u8;
    [up(c[0]), up(c[1]), up(c[2]), 255]
}

/// BlendPalette towards black by `coeff` sixteenths (the C: `c + ((0 - c) * coeff >> 4)`).
fn towards_black(c: u16, coeff: i32) -> u16 {
    let ch = channels(c).map(|v| v + ((-v * coeff) >> 4));
    (ch[0] as u16) | ((ch[1] as u16) << 5) | ((ch[2] as u16) << 10)
}

impl Scene {
    /// The palettes the BGs have this frame (BG_PLTT_ID): the background's five, the lines' (5 bet and 6 match, which the flash darkens
    /// and the payout lights replace palette 1 of), the COMBOS window's three at 7 to 9.
    fn palettes(&self, art: &Art) -> Vec<Palette> {
        let mut p = vec![[0u16; 16]; 16];
        for (i, pal) in art.bg_palettes.iter().enumerate() {
            p[i] = *pal;
        }
        p[PAL_BET as usize] = art.match_lines;
        p[PAL_MATCH as usize] = art.match_lines;
        for (i, pal) in art.combos_palettes.iter().enumerate() {
            p[7 + i] = *pal;
        }
        if let Some(f) = self.flash.filter(|f| *f >= 1) {
            let f = f as usize;
            // Task_FlashWinningLine: the payout light is one of three palettes, changing every nine frames along a sine; the match
            // lines darken with a sine of the frame, except two colours.
            p[1] = art.payout_lights[(sine(((f - 1) / 9 * 32) & 0x7F) >> 7).clamp(0, 2) as usize];
            let coeff = sine((8 * f) & 0x7F) >> 5;
            for i in 0..16 {
                if !BRIGHT.contains(&i) {
                    p[PAL_MATCH as usize][i] = towards_black(art.match_lines[i], coeff);
                }
            }
        }
        p
    }

    /// BG2's map this frame: the lines' tiles take the palette of the bet or of a win, the stopped reels' buttons their pressed tiles.
    fn background_map(&self, art: &Art) -> Vec<u16> {
        let mut map = art.bg_map.clone();
        let lines: [&[u16]; 5] = [&LINE_TLBR, &LINE_TOP, &LINE_MIDDLE, &LINE_BOTTOM, &LINE_BLTR];
        for (line, tiles) in lines.iter().enumerate() {
            let pal = if self.flash.is_some() && self.won[line] {
                PAL_MATCH
            } else if self.lit[line] {
                PAL_BET
            } else {
                PAL_NORMAL
            };
            for t in tiles.iter() {
                map[usize::from(*t)] = (map[usize::from(*t)] & 0x0FFF) | (pal << 12);
            }
        }
        for (reel, pressed) in self.pressed.iter().enumerate() {
            if *pressed {
                for (k, at) in REEL_BUTTONS[reel].iter().enumerate() {
                    map[*at] = (BUTTON_TILE + k) as u16;
                }
            }
        }
        map
    }
}

/// A BG pixel: the colour index and palette number of the map entry's tile at (x, y) of the map; `tile` gives a tile's index at an
/// offset into it (0, clear, for a tile that is not there).
fn bg_pixel(map: &[u16], x: usize, y: usize, tile: &dyn Fn(usize, usize) -> u8) -> Option<(u8, usize)> {
    let entry = map[(y / 8 % 20) * 32 + x / 8 % 32];
    let (mut px, mut py) = (x % 8, y % 8);
    if entry & 0x400 != 0 {
        px = 7 - px;
    }
    if entry & 0x800 != 0 {
        py = 7 - py;
    }
    let index = tile(usize::from(entry & 0x3FF), py * 8 + px);
    (index != 0).then_some((index, usize::from(entry >> 12)))
}

/// The frame of CLEFAIRY's animation (sAnimTable_Clefairy: the pictures and how many frames each is held).
pub fn clefairy_frame(mood: Clefairy, frames: u32) -> usize {
    let (first, hold) = match mood {
        Clefairy::Neutral => return 0,
        Clefairy::Spinning => (0, 24),
        Clefairy::Payout => (2, 28),
        Clefairy::Lose => (4, 12),
    };
    first + (frames / hold % 2) as usize
}

/// The picture: W by H RGBA pixels.
pub fn render(art: &Art, scene: &Scene) -> Vec<u8> {
    let pals = scene.palettes(art);
    let map = scene.background_map(art);
    // What each layer puts on each pixel: a 15 bit colour, or None.
    let mut obj_reel: Vec<Option<u16>> = vec![None; W * H];
    let mut obj_top: Vec<Option<u16>> = vec![None; W * H];
    // The line's squeeze and darkness as the HBlank of the line before set them.
    let line_state = |line: usize| -> (i32, i32) {
        let v = line.wrapping_sub(1);
        match v.checked_sub(WINDOW_TOP) {
            Some(i) if line >= 1 && i < WINDOW_LINES => (i32::from(REEL_AFFINE_PA[i]), i32::from(REEL_BLD_Y[i])),
            _ => (0x100, 0),
        }
    };
    // The reels: five symbols each, in the order of the sprites (the first on top).
    for reel in 0..3 {
        for j in (0..5).rev() {
            let at = ((scene.reel_pos[reel] + j as i16).rem_euclid(21)) as usize;
            let icon = crate::slots::REEL_ICONS[reel][at] as usize;
            let (pal, pixels) = &art.icons[icon];
            let (left, top) = (80 + 40 * reel as i32 - 16, 44 + 24 * j as i32 + 8 * i32::from(scene.reel_sub[reel]) - 16);
            for sy in 0..32i32 {
                let line = top + sy;
                if !(0..H as i32).contains(&line) {
                    continue;
                }
                let (pa, _) = line_state(line as usize);
                for sx in 0..32i32 {
                    let tx = (((sx - 16) * pa) >> 8) + 16;
                    let x = left + sx;
                    if !(0..32).contains(&tx) || !(0..W as i32).contains(&x) {
                        continue;
                    }
                    let index = pixels[(sy * 32 + tx) as usize];
                    if index != 0 {
                        obj_reel[line as usize * W + x as usize] = Some(art.reel_palettes[*pal][usize::from(index)]);
                    }
                }
            }
        }
    }
    // The digits and the two CLEFAIRY (priority 1).
    let mut sprite = |left: i32, top: i32, w: i32, h: i32, flip: bool, pixels: &[u8], pal: &Palette| {
        for sy in 0..h {
            for sx in 0..w {
                let (x, y) = (left + sx, top + sy);
                if !(0..W as i32).contains(&x) || !(0..H as i32).contains(&y) {
                    continue;
                }
                let tx = if flip { w - 1 - sx } else { sx };
                let index = pixels[(sy * w + tx) as usize];
                if index != 0 && obj_top[y as usize * W + x as usize].is_none() {
                    obj_top[y as usize * W + x as usize] = Some(pal[usize::from(index)]);
                }
            }
        }
    };
    for (first, value) in [(85, scene.coins), (133, scene.payout)] {
        let mut rest = i32::from(value.min(9999));
        for (i, divisor) in [1000, 100, 10, 1].into_iter().enumerate() {
            let digit = rest / divisor;
            rest -= digit * divisor;
            sprite(first + 7 * i as i32 - 4, 30 - 8, 8, 16, false, &art.digits[digit as usize], &art.digits_palette);
        }
    }
    let frame = clefairy_frame(scene.clefairy, scene.clefairy_frames);
    sprite(16 - 16, 136 - 16, 32, 32, false, &art.clefairy[frame], &art.clefairy_palette);
    sprite(224 - 16, 136 - 16, 32, 32, true, &art.clefairy[frame], &art.clefairy_palette);
    // The tile of BG2 (the machine, then the pressed buttons) and of BG1 (the COMBOS window).
    let bg2_tile = |n: usize, at: usize| -> u8 {
        if (BUTTON_TILE..BUTTON_TILE + 4).contains(&n) {
            art.buttons.get(n - BUTTON_TILE).map_or(0, |t| t[at])
        } else {
            art.bg_tiles.get(n).map_or(0, |t| t[at])
        }
    };
    let bg1_tile = |n: usize, at: usize| -> u8 { art.combos_tiles.get(n).map_or(0, |t| t[at]) };
    let open = (scene.help.min(16) * 16) as usize;
    let mut out = vec![0u8; W * H * 4];
    for y in 0..H {
        let (_, bldy) = line_state(y);
        for x in 0..W {
            // Top to bottom: BG1 inside its window, the priority 1 sprites, BG2, the reels, the backdrop.
            let combos = if open > 0 && x < open { bg_pixel(&art.combos_map, (x + 256 - open) % 256, y, &bg1_tile) } else { None };
            let (colour, darken) = if let Some((index, pal)) = combos {
                (pals[pal][usize::from(index)], false)
            } else if let Some(c) = obj_top[y * W + x] {
                (c, true)
            } else if let Some((index, pal)) = bg_pixel(&map, x, y, &bg2_tile) {
                (pals[pal][usize::from(index)], false)
            } else if let Some(c) = obj_reel[y * W + x] {
                (c, true)
            } else {
                (BACKDROP, true)
            };
            let colour = if darken && bldy > 0 {
                let ch = channels(colour).map(|v| v - ((v * bldy) >> 4));
                (ch[0] as u16) | ((ch[1] as u16) << 5) | ((ch[2] as u16) << 10)
            } else {
                colour
            };
            out[(y * W + x) * 4..][..4].copy_from_slice(&rgba(channels(colour)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up set of pictures (the tests have no game file): each symbol, CLEFAIRY frame and digit has a palette index of its own
    /// in its middle so a picture can be told from another by one pixel, and the machine is clear in a window over the reels.
    fn made_up() -> Art {
        let pal = |seed: u16| -> Palette {
            let mut p = [0u16; 16];
            for (i, c) in p.iter_mut().enumerate() {
                *c = (seed * 3 + i as u16 * 2 + 1) & 0x7FFF;
            }
            p
        };
        let block = |len: usize, fill: u8| -> Vec<u8> { vec![fill; len] };
        // The machine: tile 1 is solid (index 1), tile 0 clear; the map is solid everywhere except the reel window (tile columns 9 to 20,
        // rows 5 to 15) and the digits' places stay solid.
        let mut bg_map = vec![1u16; 640];
        for row in 5..16 {
            for col in 9..21 {
                bg_map[row * 32 + col] = 0;
            }
        }
        for t in REEL_BUTTONS.iter().flatten() {
            bg_map[*t] = 1;
        }
        Art {
            reel_palettes: (0..5).map(|n| pal(10 + n)).collect(),
            icons: (0..7).map(|n| (n % 5, block(1024, 1 + n as u8))).collect(),
            clefairy_palette: pal(30),
            clefairy: (0..6).map(|n| block(1024, 1 + n as u8)).collect(),
            digits_palette: pal(40),
            digits: (0..10).map(|n| block(128, 1 + n as u8)).collect(),
            bg_palettes: (0..5).map(pal).collect(),
            bg_tiles: vec![block(64, 0), block(64, 1)],
            bg_map,
            match_lines: pal(50),
            payout_lights: (0..3).map(|n| pal(60 + n)).collect(),
            buttons: (0..4).map(|_| block(64, 2)).collect(),
            combos_palettes: (0..3).map(|n| pal(70 + n)).collect(),
            combos_tiles: vec![block(64, 0), block(64, 3)],
            combos_map: vec![1u16 | (7 << 12); 640],
        }
    }

    fn scene() -> Scene {
        Scene {
            reel_pos: [0, 0, 0],
            reel_sub: [0, 0, 0],
            coins: 1234,
            payout: 56,
            lit: [false; 5],
            won: [false; 5],
            flash: None,
            pressed: [false; 3],
            clefairy: Clefairy::Neutral,
            clefairy_frames: 0,
            help: 0,
        }
    }

    fn pixel(img: &[u8], x: usize, y: usize) -> [u8; 4] {
        img[(y * W + x) * 4..][..4].try_into().unwrap()
    }

    /// The screen's layout, from the C's own numbers: the reels' symbols stand 40 pixels apart from x 80 (centres), 24 apart from y 44,
    /// and move 8 pixels for each of the three steps between two symbols; the credit digits stand at x 85 and the payout's at 133, y 22
    /// to 38; the two CLEFAIRY at 16 and 224, y 120 to 152 (the right one turned round); the machine hides what lies behind it.
    #[test]
    fn the_screen_lays_its_pictures_where_the_c_puts_them() {
        let art = made_up();
        let img = render(&art, &scene());
        assert_eq!(img.len(), W * H * 4);
        let at = |c: u16| rgba(channels(c));
        // The middle symbol of the middle reel (sprite 2: reel_pos + 2) shows in the window at its centre (120, 92).
        let middle = crate::slots::REEL_ICONS[1][2] as usize;
        let pal = art.icons[middle].0;
        assert_eq!(pixel(&img, 120, 92), at(art.reel_palettes[pal][1 + middle]), "the middle symbol");
        // A step down moves it 8 pixels: the symbol that was at 92 is at 100.
        let mut s = scene();
        s.reel_sub = [0, 1, 0];
        let moved = render(&art, &s);
        assert_eq!(pixel(&moved, 120, 100), at(art.reel_palettes[pal][1 + middle]), "a step is 8 pixels");
        // Outside the window the machine is drawn (the solid tile, palette 0 index 1), the reels behind it.
        assert_eq!(pixel(&img, 4, 92), at(art.bg_palettes[0][1]));
        // The credit digits 1, 2, 3, 4 at x 85 + 7 i (their left edges at 81 + 7 i), the first at the top of its 16 lines.
        assert_eq!(pixel(&img, 81, 22), at(art.digits_palette[1 + 1]));
        assert_eq!(pixel(&img, 89, 22), at(art.digits_palette[1 + 2]));
        assert_eq!(pixel(&img, 129, 22), at(art.digits_palette[1 + 0]), "the payout's first digit (0056) at 129");
        // CLEFAIRY: the left one's corner at (0, 120), the right one's at (208, 120), both the neutral picture.
        let neutral = at(art.clefairy_palette[1]);
        assert_eq!(pixel(&img, 0, 140), neutral);
        assert_eq!(pixel(&img, 239, 140), neutral);
        // The animation: spinning shows its second picture after 24 frames, a win its dance's, a loss the fall.
        assert_eq!(clefairy_frame(Clefairy::Spinning, 23), 0);
        assert_eq!(clefairy_frame(Clefairy::Spinning, 24), 1);
        assert_eq!(clefairy_frame(Clefairy::Payout, 28), 3);
        assert_eq!(clefairy_frame(Clefairy::Lose, 12), 5);
        assert_eq!(clefairy_frame(Clefairy::Neutral, 99), 0);
    }

    /// The HBlank's drum: at the window's first and last lines the symbols are darker and narrower than in the middle.
    #[test]
    fn the_reels_curve_at_the_window_edges() {
        let art = made_up();
        let img = render(&art, &scene());
        // On a line in the middle (no darkness) the reel's own colour; on the line the table makes darkest it is darker.
        let middle = pixel(&img, 120, 92);
        let dark_line = (WINDOW_TOP + 1..WINDOW_TOP + 1 + WINDOW_LINES).find(|l| REEL_BLD_Y[l - WINDOW_TOP - 1] >= 8).expect("a dark line");
        let top = pixel(&img, 120, dark_line);
        assert!(top[0] as u32 + top[1] as u32 + top[2] as u32 <= middle[0] as u32 + middle[1] as u32 + middle[2] as u32, "{top:?} {middle:?}");
        assert!(REEL_AFFINE_PA[0] > 0x100 && REEL_AFFINE_PA[WINDOW_LINES / 2] == 0x100 && REEL_BLD_Y[WINDOW_LINES / 2] == 0);
    }

    /// The bet lights, a win's flash, the pressed buttons and the COMBOS window each change the picture where FireRed changes it.
    #[test]
    fn lights_buttons_and_the_combos_window_change_their_own_tiles() {
        let art = made_up();
        let base = render(&art, &scene());
        let tile = |t: usize| ((t % 32) * 8 + 1, (t / 32) * 8 + 1);
        // The middle line's tile at map entry 0x144 takes palette 5 when a bet lights it.
        let mut s = scene();
        s.lit[2] = true;
        let lit = render(&art, &s);
        let (x, y) = tile(usize::from(LINE_MIDDLE[0]));
        assert_ne!(pixel(&lit, x, y), pixel(&base, x, y));
        assert_eq!(pixel(&lit, x, y), rgba(channels(art.match_lines[1])));
        // A won line flashes in palette 6, which is not the bet's colour once the flash has darkened it.
        s.won[2] = true;
        s.flash = Some(2);
        let flash = render(&art, &s);
        assert_ne!(pixel(&flash, x, y), pixel(&lit, x, y));
        // A stopped reel's button shows the pressed tile (index 2 of the button's own tiles).
        let mut s = scene();
        s.pressed[1] = true;
        let pressed = render(&art, &s);
        let (bx, by) = tile(REEL_BUTTONS[1][0]);
        assert_eq!(pixel(&pressed, bx, by), rgba(channels(art.bg_palettes[0][2])));
        assert_ne!(pixel(&pressed, bx, by), pixel(&base, bx, by));
        // The COMBOS window opens from the left a sixteenth of the screen's width at a time: half open, the left half shows it.
        let mut s = scene();
        s.help = 8;
        let half = render(&art, &s);
        assert_eq!(pixel(&half, 10, 80), rgba(channels(art.combos_palettes[0][3])));
        assert_eq!(pixel(&half, 200, 80), pixel(&base, 200, 80));
        s.help = 16;
        let whole = render(&art, &s);
        assert_eq!(pixel(&whole, 239, 80), rgba(channels(art.combos_palettes[0][3])));
    }

    /// The file the importer writes names every symbol the screen draws, and a file without one is refused.
    #[test]
    fn the_importers_file_names_every_symbol_and_a_missing_one_is_refused() {
        let hex = |n: usize, d: char| d.to_string().repeat(n);
        let pal: Vec<u16> = (0..16).collect();
        let mut icons = serde_json::Map::new();
        for name in ICON_NAMES {
            icons.insert(name.into(), serde_json::json!({"palette": 0, "pixels": hex(1024, '1')}));
        }
        let file = |icons: &serde_json::Map<String, serde_json::Value>| {
            serde_json::json!({
                "reel_palettes": vec![pal.clone(); 5],
                "icons": icons,
                "clefairy": {"palette": pal, "frames": vec![hex(1024, '1'); 6]},
                "digits": {"palette": pal, "digits": vec![hex(128, '1'); 10]},
                "bg": {"palettes": vec![pal.clone(); 5], "tiles": vec![hex(64, '1'); 4], "tilemap": vec![0; 640], "match_lines": pal,
                    "payout_lights": vec![pal.clone(); 3], "button_pressed": vec![hex(64, '2'); 4]},
                "combos": {"palettes": vec![pal.clone(); 3], "tiles": vec![hex(64, '1'); 2], "tilemap": vec![0; 640]},
            })
            .to_string()
        };
        assert!(Art::from_json(&file(&icons)).is_ok());
        for name in ICON_NAMES {
            let mut without = icons.clone();
            without.remove(name);
            let e = Art::from_json(&file(&without)).err().expect("a symbol missing");
            assert!(e.contains(name), "{e}");
        }
    }
}
