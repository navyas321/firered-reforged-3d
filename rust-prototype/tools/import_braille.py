"""Makes data/braille.json: FireRed's braille font and the text cursor, read from the pinned decompilation's pictures.

source: `graphics/fonts/braille.png` (FONT_BRAILLE: 64 glyphs of 16x16 pixels, 16 to a row, the glyph of a cell code `c` at column
c % 16, row c // 16; braille_text.c DecompressGlyph_Braille draws a glyph as 16 pixels wide and 16 high) and
`graphics/fonts/down_arrow_3.png` (the cursor CreateTextCursorSprite(0, ...) puts: sSpriteSheets_TextCursor[0], a 16x16 sprite).

Output: `glyphs` is 64 pictures, each 16 strings of 16 pixel values ('0' to '3'; in the text printer's colours 0 is nothing, 1 the
text, 2 the shadow, 3 the window); `font_colors` those three colours of the standard menu palette; `cursor` the 16x16 sprite as palette
indices ('0' is clear) with `cursor_colors` its colours of the same palette; `cursor_bob` the sprite's y offsets (SpriteCB_TextCursor: 0, 1, 2, 1, each
held CURSOR_DELAY + 1 frames of the game's 60 a second). Nothing is typed in."""
import hashlib
import json
import re
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
sources = {}


def picture(path):
    raw = (REF / path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    im = Image.open(REF / path)
    assert im.mode == 'P', path
    return im


def rows(im, x0, y0, w, h):
    return [''.join(str(im.getpixel((x0 + x, y0 + y))) for x in range(w)) for y in range(h)]


font = picture('graphics/fonts/braille.png')
assert font.size == (256, 64), font.size
glyphs = [rows(font, (c % 16) * 16, (c // 16) * 16, 16, 16) for c in range(64)]
# The colours are the text window's: the printer's text colour 2, shadow 3 and window 1 of the standard menu palette (FONT_BRAILLE's
# fgColor 2, shadowColor 3, bgColor 1 in new_menu_helpers.c), a glyph's pixel 1 being the text, 2 the shadow and 3 the window.
pal_text = (REF / 'graphics/interface/std_menu.pal').read_text(encoding='utf-8').split()
sources['graphics/interface/std_menu.pal'] = hashlib.sha256((REF / 'graphics/interface/std_menu.pal').read_bytes()).hexdigest()
std = [[int(v) for v in pal_text[3 + 3 * i:6 + 3 * i]] for i in range(16)]
font_colors = [std[2], std[3], std[1]]
arrow = picture('graphics/fonts/down_arrow_3.png')
assert arrow.size == (16, 16), arrow.size
used = sorted({arrow.getpixel((x, y)) for x in range(16) for y in range(16)})
cursor_colors = {str(i): std[i] for i in used if i}  # the sprite uses gStandardMenuPalette (text.c sSpritePalettes_TextCursor)
text_c = (REF / 'src/text.c').read_text(encoding='utf-8')
sources['src/text.c'] = hashlib.sha256((REF / 'src/text.c').read_bytes()).hexdigest()
found = re.search(r'#define CURSOR_DELAY (\d+)', text_c)
assert found, 'CURSOR_DELAY not found in src/text.c'
delay = int(found.group(1))
# SpriteCB_TextCursor: its states 0, 1, 2, 3 in order, each setting y2 after sDelay (CURSOR_DELAY) frames counted down; read from its body.
body = re.search(r'static void SpriteCB_TextCursor\(struct Sprite \*sprite\)\s*\{(.*?)\n\}', text_c, re.S)
assert body, 'SpriteCB_TextCursor not found in src/text.c'
cases = [(int(n), int(y)) for n, y in re.findall(r'case (\d+):\s*sprite->y2 = (\d+);', body.group(1))]
assert [n for n, _ in cases] == [0, 1, 2, 3], cases
bob = [y for _, y in cases]
out = dict(revision=REV, glyphs=glyphs, font_colors=font_colors, cursor=rows(arrow, 0, 0, 16, 16), cursor_colors=cursor_colors,
           cursor_bob=bob, cursor_frames=delay + 1)
(ROOT / 'data/braille.json').write_text(json.dumps(out, indent=1) + '\n', encoding='utf-8')
(ROOT / 'data/braille-provenance.json').write_text(json.dumps(dict(revision=REV, sources=sources, glyphs=len(glyphs)), indent=2) + '\n', encoding='utf-8')
print(f'Braille: {len(glyphs)} glyphs, cursor {len(used) - 1} colours')
