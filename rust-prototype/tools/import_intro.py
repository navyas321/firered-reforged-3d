"""Import Oak's welcome from the pinned source (0.10.0 S-3, Y-4 to Y-6): its texts (data/text/new_game_intro.inc)
and FireRed's preset names (src/oak_speech.c sMaleNameChoices, sFemaleNameChoices, sRivalNameChoices, the FIRERED
branch), and the few words of src/strings.c the welcome shows (BOY, GIRL, the naming screen's titles), into data/intro.json. Texts are kept as the source writes them ("\\n", "\\p", "{PLAYER}", the closing
"$"); the game reads them as it reads the scripts' texts. Nothing is typed in by hand."""
import hashlib
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
assert subprocess.check_output(['git', '-C', str(REF), 'rev-parse', 'HEAD'], text=True).strip() == REV
sources = {}


def read(path):
    raw = (REF / path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    return raw.decode('utf-8')


def texts(inc):
    """Every label of a text file and its text: the .string lines after `label::`, joined as written."""
    out, label = {}, None
    for line in inc.splitlines():
        m = re.match(r'^(\w+)::\s*$', line)
        if m:
            label = m.group(1)
            out[label] = ''
            continue
        m = re.match(r'^\s*\.string\s+"(.*)"\s*$', line)
        if m and label:
            out[label] += m.group(1)
    return out


def firered_branch(body):
    """The FIRERED side of an `#if defined(FIRERED) ... #elif defined(LEAFGREEN) ... #endif` block, the rest kept."""
    body = re.sub(r'#if defined\(FIRERED\)(.*?)#elif defined\(LEAFGREEN\).*?#endif', r'\1', body, flags=re.S)
    assert '#if' not in body and '#elif' not in body, body
    return body


def name_list(src, array, words):
    m = re.search(r'static const u8 \*const ' + array + r'\[\]\s*=\s*\{(.*?)\};', src, re.S)
    assert m, array
    labels = re.findall(r'(gNameChoice_\w+)', firered_branch(m.group(1)))
    return [words[label].rstrip('$') for label in labels]


inc = texts(read('data/text/new_game_intro.inc'))
src = read('src/oak_speech.c')
strings = read('src/strings.c')


def word(label):
    """One of strings.c's `const u8 label[] = _("...");` words."""
    m = re.search(r'const u8 ' + label + r'\[\]\s*=\s*_\("(.*?)"\);', strings)
    assert m, label
    return m.group(1)


# BOY / GIRL (AskPlayerGender's menu), YES / NO and the naming screen's titles (naming_screen.c).
words = {label: word(label) for label in ['gText_Boy', 'gText_Girl', 'gText_Yes', 'gText_No', 'gText_YourName', 'gText_RivalsName']}
names = {
    'boy': name_list(src, 'sMaleNameChoices', inc),
    'girl': name_list(src, 'sFemaleNameChoices', inc),
    'rival': name_list(src, 'sRivalNameChoices', inc),
}
# Where a new game begins (new_game.c WarpToPlayersRoom: SetWarpDestination(MAP_GROUP(m), MAP_NUM(m), -1, x, y)), the
# map by its folder name (data/maps/<name>/map.json's "id"), as world.json's "source" names it.
newgame = read('src/new_game.c')
m = re.search(r'static void WarpToPlayersRoom\(void\)\s*\{\s*SetWarpDestination\(MAP_GROUP\((\w+)\), MAP_NUM\(\1\), -1, (\d+), (\d+)\);', newgame)
assert m, 'WarpToPlayersRoom'
start_map = next(json.loads((d / 'map.json').read_text(encoding='utf-8'))['name'] for d in (REF / 'data/maps').iterdir()
                 if (d / 'map.json').is_file() and json.loads((d / 'map.json').read_text(encoding='utf-8'))['id'] == m.group(1))
start = dict(source=start_map, x=int(m.group(2)), y=int(m.group(3)))
assert start == dict(source='PalletTown_PlayersHouse_2F', x=6, y=6), start
# PrintNameChoiceOptions (oak_speech.c): NEW NAME, then as many of the list as the rival's list holds.
shown = len(names['rival'])
assert names['boy'][:4] == ['RED', 'FIRE', 'ASH', 'KENE'], names['boy']
assert names['girl'][:4] == ['RED', 'FIRE', 'OMI', 'JODI'], names['girl']
assert names['rival'] == ['GREEN', 'GARY', 'KAZ', 'TORU'], names['rival']
wanted = [k for k in inc if k.startswith(('gOakSpeech_Text_', 'gPikachuIntro_Text_', 'gControlsGuide_Text_'))]
wanted += ['gOtherText_NewName']
out = dict(revision=REV, names=names, shown=shown, new_name=inc['gOtherText_NewName'].rstrip('$'), words=words, start=start,
           texts={k: inc[k] for k in sorted(wanted)})
(ROOT / 'data/intro.json').write_text(json.dumps(out, indent=1, ensure_ascii=False) + '\n', encoding='utf-8')
(ROOT / 'data/intro-provenance.json').write_text(
    json.dumps(dict(revision=REV, sources=sources, texts=len(out['texts']),
                    names={k: len(v) for k, v in names.items()}), indent=2) + '\n', encoding='utf-8')
print(f"Intro: {len(out['texts'])} texts; names boy {len(names['boy'])}, girl {len(names['girl'])}, rival {len(names['rival'])}")
