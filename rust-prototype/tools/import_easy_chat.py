"""Import the Easy Chat word table for the Trainer Tower's speeches (0.22.0 TT-3) into data/easy_chat.json, from the pinned
source: `include/constants/easy_chat.h` (every EC_WORD_* name and its group/index), the word text of each plain group
(`src/data/easy_chat/*.h`), the species and move names the Pokemon and move groups show (`src/data/text/*_names.h`), and the
width of every glyph of FireRed's normal font (`src/text.c`, through `charmap.txt`), which decides how a speech is laid out
(TT_ConvertEasyChatMessageToString: 3 columns by 2 rows, or 2 by 3 when that is over 196 pixels wide). Nothing is typed in.

Output: `words` maps a word's name to its text (`EC_WORD_GOTCHA` -> "GOTCHA"), and so does each `EC_MOVE(X)`, `EC_MOVE2(X)`,
`EC_POKEMON(X)`, `EC_POKEMON2(X)` the Tower's sets write; `widths` maps a character to its pixel width; `unknown` is the text
FireRed shows for a word that is not in its group ("???")."""
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
sources = {}


def read(path):
    raw = (REF / path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    return raw.decode('utf-8')


ec_h = read('include/constants/easy_chat.h')
groups = {n: int(v, 0) for n, v in re.findall(r'#define\s+(EC_GROUP_\w+)\s+(0x[0-9A-Fa-f]+|\d+)\b', ec_h)}
assert len(groups) == 22 and groups['EC_GROUP_TRENDY_SAYING'] == 0x14, groups

# Each plain group's words, by index: the order of the struct array, each entry's `.text = sEasyChatWord_X`.
group_files = {
    'EC_GROUP_TRAINER': 'trainer', 'EC_GROUP_STATUS': 'status', 'EC_GROUP_BATTLE': 'battle', 'EC_GROUP_GREETINGS': 'greetings',
    'EC_GROUP_PEOPLE': 'people', 'EC_GROUP_VOICES': 'voices', 'EC_GROUP_SPEECH': 'speech', 'EC_GROUP_ENDINGS': 'endings',
    'EC_GROUP_FEELINGS': 'feelings', 'EC_GROUP_CONDITIONS': 'conditions', 'EC_GROUP_ACTIONS': 'actions',
    'EC_GROUP_LIFESTYLE': 'lifestyle', 'EC_GROUP_HOBBIES': 'hobbies', 'EC_GROUP_TIME': 'time', 'EC_GROUP_MISC': 'misc',
    'EC_GROUP_ADJECTIVES': 'adjectives', 'EC_GROUP_EVENTS': 'events', 'EC_GROUP_TRENDY_SAYING': 'trendy_saying'}
text_of_group = {}  # group number -> [text, ...] by index
for gname, f in group_files.items():
    src = read(f'src/data/easy_chat/easy_chat_group_{f}.h')
    strings = {n: t for n, t in re.findall(r'static const u8 (sEasyChatWord_\w+)\[\] = _\("((?:[^"\\]|\.)*)"\);', src)}
    order = re.findall(r'\.text = (sEasyChatWord_\w+)', src)
    assert order and all(o in strings for o in order), gname
    text_of_group[groups[gname]] = [strings[o] for o in order]

# Names of the words: `#define EC_WORD_X (EC_GROUP_Y << 9) | 0xN`.
words = {}
for name, g, idx in re.findall(r'#define\s+(EC_WORD_\w+)\s+\((EC_GROUP_\w+) << 9\) \| (0x[0-9A-Fa-f]+|\d+)', ec_h):
    g, idx = groups[g], int(idx, 0)
    if g in text_of_group:
        assert idx < len(text_of_group[g]), (name, idx)
        words[name] = text_of_group[g][idx]
    # Pokemon and move groups have no EC_WORD_ names: they are written EC_MOVE(X) and the like.
assert len(words) > 900, len(words)

# Species and move names, and the macros the Tower's sets write.
species_h = read('include/constants/species.h')
moves_h = read('include/constants/moves.h')
species_names = dict(re.findall(r'\[(SPECIES_\w+)\]\s*=\s*_\("((?:[^"\\]|\.)*)"\)', read('src/data/text/species_names.h')))
move_names = dict(re.findall(r'\[(MOVE_\w+)\]\s*=\s*_\("((?:[^"\\]|\.)*)"\)', read('src/data/text/move_names.h')))
sets_c = read('src/trainer_tower_sets.c')
for macro, prefix, names in (('EC_MOVE', 'MOVE_', move_names), ('EC_MOVE2', 'MOVE_', move_names),
                             ('EC_POKEMON', 'SPECIES_', species_names), ('EC_POKEMON2', 'SPECIES_', species_names)):
    for arg in set(re.findall(r'\b' + macro + r'\((\w+)\)', sets_c)):
        words[f'{macro}({arg})'] = names[prefix + arg]

# The normal font's widths: by the byte the character is stored as (charmap.txt).
text_c = read('src/text.c')
body = re.search(r'sFontNormalLatinGlyphWidths\[\] =\s*\{(.*?)\};', text_c, re.S).group(1)
glyph_widths = [int(x) for x in re.findall(r'\d+', body)]
assert len(glyph_widths) == 512, len(glyph_widths)  # glyph ids 0-255 are the charmap's bytes; the rest are the extra symbols
charmap = {}
for line in read('charmap.txt').splitlines():
    m = re.match(r"^'(\\'|.)'\s*=\s*([0-9A-Fa-f]{2})\s*$", line)
    if m:
        charmap[m.group(1).replace("\\'", "'")] = int(m.group(2), 16)
used = set(' ') | {c for t in words.values() for c in t}
widths = {c: glyph_widths[charmap[c]] for c in sorted(used) if c in charmap}
unknown = re.search(r'gText_ThreeQuestionMarks\[\] = _\("(.*?)"\)', read('src/strings.c')).group(1)
assert unknown == '???'
widths.update({c: glyph_widths[charmap[c]] for c in unknown})

(ROOT / 'data/easy_chat.json').write_text(
    json.dumps(dict(revision=REV, unknown=unknown, words=words, widths=widths), indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
(ROOT / 'data/easy_chat-provenance.json').write_text(
    json.dumps(dict(revision=REV, sources=sources, words=len(words), glyphs=len(widths)), indent=2) + '\n', encoding='utf-8')
print(f'Easy Chat: {len(words)} words, {len(widths)} glyph widths')
