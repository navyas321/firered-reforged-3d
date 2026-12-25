"""Every FIRERED / LEAFGREEN conditional in the pinned decomp, each with the importer that honours it or the reason nothing
reads it (BL-3254). A new conditional after a pin change (or a file that starts being read by an importer) fails this test
until someone sorts it: the game is a FireRed game, and a source holding both versions must be read on FireRed's side, never
by last-wins or first-wins over the raw text.

An 'honoured' file names the importer and the text that proves it reads the FireRed side; an 'unread' file names why, and the
test checks that no importer opens it. Run: python -I tools/test_version_conditionals.py
"""
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
TOOLS = ROOT / 'tools'
SCAN = ['src', 'data', 'include', 'constants', 'asm']
# A conditional directive that names a version: C's #if / #ifdef / #ifndef / #elif, assembler's .if / .ifdef / .ifndef.
CONDITIONAL = re.compile(r'^\s*[#.]\s*(if|ifdef|ifndef|elif)\b.*\b(FIRERED|LEAFGREEN)\b')

HONOURED, UNREAD = 'honoured', 'unread'
FILES = {
    'data/maps/CeladonCity_GameCorner_PrizeRoom/scripts.inc': (HONOURED, 'import_field.py', r"\.ifdef\s+LEAFGREEN"),
    'src/data/pokemon/level_up_learnsets.h': (HONOURED, 'import_core.py', 'firered_text(read(\'src/data/pokemon/level_up_learnsets.h\'))'),
    'src/data/pokemon/pokedex_text.h': (HONOURED, 'import_core.py', 'pokedex_text_fr.h'),
    'src/data/wild_encounters.json.txt': (HONOURED, 'import_encounters.py', '"LeafGreen" in e["base_label"]'),
    'src/oak_speech.c': (HONOURED, 'import_intro.py', 'def firered_branch'),
    'src/pokemon.c': (HONOURED, 'import_core.py', 'firered_deoxys_base(read(\'src/pokemon.c\'))'),
    'src/script_menu.c': (HONOURED, 'import_core.py', "active_lines(sets_text, {'FIRERED': 1"),
    'constants/version.inc': (UNREAD, 'sets GAME_VERSION for the assembler: the game has its own version'),
    'include/config.h': (UNREAD, "the C build's GAME_VERSION macro: nothing of the game's data"),
    'src/credits.c': (UNREAD, "the credits' title text: the credits are not in the game"),
    'src/graphics.c': (UNREAD, "the title logo's pictures come from the player's own file (the tile colours' tool that read its names is gone)"),
    'src/data/graphics/pokemon.h': (UNREAD, "DEOXYS's formes' pictures: from the player's own FireRed file (import_battle_art), which is FireRed's ATTACK forme"),
    'src/menu2.c': (UNREAD, "DEOXYS's place in a Hall of Fame / summary picture table: not in the game"),
    'src/mystery_event_script.c': (UNREAD, "MYSTERY EVENT's version mask: the link features are not in the game"),
    'src/mystery_gift.c': (UNREAD, "MYSTERY GIFT's version code: the link features are not in the game"),
    'src/rom_header_gf.c': (UNREAD, "the ROM header's game name: not the game's data"),
    'src/slot_machine.c': (UNREAD, "the slot machine's pictures come from the player's own FireRed file (import_battle_art reads that file, never this source); its rules are in src/slots.rs"),
    'src/string_util.c': (UNREAD, "the {RUBY} / {SAPPHIRE} text placeholder: no imported text uses it"),
    'src/title_screen.c': (UNREAD, "the title screen's kind (CHARIZARD / VENUSAUR): the game has its own title"),
    'src/data/ingame_trades.h': (HONOURED, 'import_core.py', "firered_text(read('src/data/ingame_trades.h'))"),
}


def found():
    out = set()
    for top in SCAN:
        for path in (REF / top).rglob('*'):
            if path.suffix not in ('.c', '.h', '.inc', '.s', '.txt', '.json', '.mk'):
                continue
            try:
                text = path.read_text(encoding='utf-8', errors='replace')
            except OSError:
                continue
            if any(CONDITIONAL.match(line) for line in text.splitlines()):
                out.add(path.relative_to(REF).as_posix())
    return out


NEEDS_REF = unittest.skipUnless(REF.is_dir(), 'no FireRed reference folder (reference/pokefirered) in this tree')

class Conditionals(unittest.TestCase):
    @NEEDS_REF
    def test_every_conditional_file_is_sorted(self):
        have = found()
        self.assertEqual(sorted(have - set(FILES)), [], 'a file with a FIRERED / LEAFGREEN conditional that nobody has sorted: add it to FILES with the importer that honours it or the reason nothing reads it')
        self.assertEqual(sorted(set(FILES) - have), [], 'a file on the list that no longer has a conditional')

    def test_each_one_is_honoured_or_unread(self):
        tools = {p.name: p.read_text(encoding='utf-8', errors='replace') for p in TOOLS.glob('*.py') if not p.name.startswith('test_')}
        importers = {n: t for n, t in tools.items() if n.startswith('import_')}
        for path, row in FILES.items():
            if row[0] == HONOURED:
                importer, marker = row[1], row[2]
                self.assertIn(marker, tools[importer], f'{path}: {importer} does not show how it reads the FireRed side')
            else:
                # Nothing opens the file: no importer (or helper tool) names it.
                name = path.split('/', 1)[1] if path.startswith(('src/', 'include/')) else path
                needle = 'graphics/pokemon.h' if name.endswith('graphics/pokemon.h') else name
                for tool, text in tools.items():
                    self.assertNotIn(needle, text, f'{path} is marked unread but {tool} names it: sort it')


if __name__ == '__main__':
    unittest.main()
