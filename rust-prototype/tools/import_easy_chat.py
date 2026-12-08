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
word_values = {}
for name, g, idx in re.findall(r'#define\s+(EC_WORD_\w+)\s+\((EC_GROUP_\w+) << 9\) \| (0x[0-9A-Fa-f]+|\d+)', ec_h):
    g, idx = groups[g], int(idx, 0)
    if g in text_of_group:
        assert idx < len(text_of_group[g]), (name, idx)
        words[name] = text_of_group[g][idx]
        word_values[name] = (g << 9) | idx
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

# The screen's groups (easy_chat.c, src/data/easy_chat/*.h): for each group number its name (strings.c) and the words it lists in the order
# the screen shows them, each as the word's value (group << 9 | index) and its text. A plain group lists the entries of its struct array in
# order, each entry's `.alphabeticalOrder` being the index of the word it shows, kept when `enabled`; the Pokemon and move groups list the
# values of their arrays (species and move numbers), by the names the game shows. A species word also carries its name (`mon`), for the
# Pokedex it must have seen (UnlockedECMonOrMove).
group_names = {g: t for g, t in ((groups[n], t) for n, t in (
    ('EC_GROUP_POKEMON', 'POKéMON'), ('EC_GROUP_TRAINER', 'TRAINER'), ('EC_GROUP_STATUS', 'STATUS'), ('EC_GROUP_BATTLE', 'BATTLE'),
    ('EC_GROUP_GREETINGS', 'GREETINGS'), ('EC_GROUP_PEOPLE', 'PEOPLE'), ('EC_GROUP_VOICES', 'VOICES'), ('EC_GROUP_SPEECH', 'SPEECH'),
    ('EC_GROUP_ENDINGS', 'ENDINGS'), ('EC_GROUP_FEELINGS', 'FEELINGS'), ('EC_GROUP_CONDITIONS', 'CONDITIONS'),
    ('EC_GROUP_ACTIONS', 'ACTIONS'), ('EC_GROUP_LIFESTYLE', 'LIFESTYLE'), ('EC_GROUP_HOBBIES', 'HOBBIES'), ('EC_GROUP_TIME', 'TIME'),
    ('EC_GROUP_MISC', 'MISC.'), ('EC_GROUP_ADJECTIVES', 'ADJECTIVES'), ('EC_GROUP_EVENTS', 'EVENTS'), ('EC_GROUP_MOVE_1', 'MOVE 1'),
    ('EC_GROUP_MOVE_2', 'MOVE 2'), ('EC_GROUP_TRENDY_SAYING', 'TRENDY SAYING'), ('EC_GROUP_POKEMON_2', 'POKéMON2')))}
strings_c = read('src/strings.c')
for gname, label in (('Pokemon', 'EC_GROUP_POKEMON'), ('Trainer', 'EC_GROUP_TRAINER'), ('Misc', 'EC_GROUP_MISC'), ('Pokemon2', 'EC_GROUP_POKEMON_2'),
                     ('Move1', 'EC_GROUP_MOVE_1'), ('TrendySaying', 'EC_GROUP_TRENDY_SAYING')):
    assert re.search(r'gEasyChatGroupName_' + gname + r'\[\] = _\("' + re.escape(group_names[groups[label]]) + r'"\)', strings_c), gname
species_values = {n: int(v) for n, v in re.findall(r'#define\s+(SPECIES_\w+)\s+(\d+)\b', species_h)}
move_values = {n: int(v) for n, v in re.findall(r'#define\s+(MOVE_\w+)\s+(\d+)\b', moves_h)}
groups_c = read('src/data/easy_chat/easy_chat_groups.h')
group_sizes = re.findall(r'\.numWords = (\d+),\s*\.numEnabledWords = (\d+)', groups_c)
assert len(group_sizes) == 22, len(group_sizes)
value_files = {'EC_GROUP_POKEMON_2': ('pokemon', species_values, species_names), 'EC_GROUP_POKEMON': ('pokemon2', species_values, species_names),
               'EC_GROUP_MOVE_1': ('move_1', move_values, move_names), 'EC_GROUP_MOVE_2': ('move_2', move_values, move_names)}
easy_groups = {}
for gname, number in groups.items():
    if gname == 'EC_GROUP_TRENDY_SAYING':
        continue
    listed = []
    if gname in value_files:
        f, values, names = value_files[gname]
        order = re.findall(r'\b((?:SPECIES|MOVE)_\w+),', read(f'src/data/easy_chat/easy_chat_group_{f}.h'))
        assert len(order) == int(group_sizes[number][0]), gname
        for constant in order:
            listed.append(dict(value=(number << 9) | values[constant], text=names[constant], **({'mon': constant} if constant.startswith('SPECIES_') else {})))
    else:
        src = read(f'src/data/easy_chat/easy_chat_group_{group_files[gname]}.h')
        entries = re.findall(r'\.text = (\w+),\s*\.alphabeticalOrder = (\d+),\s*\.enabled = (\w+)', src)
        assert len(entries) == int(group_sizes[number][0]), gname
        # IsEasyChatWordEnabled reads words[wordIndex].enabled: the entry AT the word's index, not the entry whose own number it is.
        enabled = {i: e == 'TRUE' for i, (_, _, e) in enumerate(entries)}
        enabled_count = int(group_sizes[number][1])
        for _, ao, _ in entries:
            if enabled[int(ao)]:
                listed.append(dict(value=(number << 9) | int(ao), text=text_of_group[number][int(ao)]))
        assert len(listed) == enabled_count, (gname, len(listed), enabled_count)
    easy_groups[str(number)] = dict(name=group_names[number], words=listed)

# The alphabetical mode (easy_chat_words_by_letter.h, PopulateAlphabeticalGroups): for each of the 27 letters (0 the others, 1 to 26 A to Z) the
# words it lists in order, each entry the values that stand for one line of the list: one word, or, after `-1, N` (EC_WORD_UNDEFINED, N), the N
# words that share a line (a species written in both Pokemon groups): the line is listed once, as the first of them the player may use.
by_letter_h = read('src/data/easy_chat/easy_chat_words_by_letter.h')
macro_groups = {'EC_POKEMON': 'EC_GROUP_POKEMON', 'EC_POKEMON2': 'EC_GROUP_POKEMON_2', 'EC_MOVE': 'EC_GROUP_MOVE_1', 'EC_MOVE2': 'EC_GROUP_MOVE_2'}


def by_letter_value(token):
    if token in word_values:
        return word_values[token]
    m = re.fullmatch(r'(EC_\w+)\((\w+)\)', token)
    assert m and m.group(1) in macro_groups, token
    constant = ('SPECIES_' if 'POKEMON' in m.group(1) else 'MOVE_') + m.group(2)
    return (groups[macro_groups[m.group(1)]] << 9) | (species_values if 'POKEMON' in m.group(1) else move_values)[constant]


letter_arrays = {n: body for n, body in re.findall(r'sEasyChatWordsByLetter_(\w+)\[\] = \{(.*?)\};', by_letter_h, re.S)}
letters = ['Others'] + [chr(ord('A') + i) for i in range(26)]
counts = [int(n) for n in re.findall(r'\.numWords = (\d+),', by_letter_h[by_letter_h.index('sEasyChatWordsByLetterPointers'):])]
assert len(counts) == 27 and set(letters) == set(letter_arrays), (len(counts), sorted(letter_arrays))
by_letter = []
for letter, count in zip(letters, counts):
    tokens = [t.strip() for t in re.sub(r'//[^\n]*', '', letter_arrays[letter]).split(',') if t.strip()]
    lines, i, read_count = [], 0, 0
    while i < len(tokens):
        if tokens[i] == '-1':
            n = int(tokens[i + 1])
            lines.append([by_letter_value(t) for t in tokens[i + 2:i + 2 + n]])
            i += 2 + n
            read_count += 2 + n
        else:
            lines.append([by_letter_value(tokens[i])])
            i += 1
            read_count += 1
    assert read_count == count, (letter, read_count, count)
    by_letter.append(lines)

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
    json.dumps(dict(revision=REV, unknown=unknown, words=words, values=word_values, widths=widths, groups=easy_groups, by_letter=by_letter), indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
(ROOT / 'data/easy_chat-provenance.json').write_text(
    json.dumps(dict(revision=REV, sources=sources, words=len(words), glyphs=len(widths), groups=len(easy_groups), letters=len(by_letter)), indent=2) + '\n', encoding='utf-8')
print(f'Easy Chat: {len(words)} words, {len(widths)} glyph widths, {sum(len(l) for l in by_letter)} alphabetical lines in {len(by_letter)} letters')
