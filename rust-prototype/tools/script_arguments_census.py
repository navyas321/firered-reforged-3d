"""Argument-level census of every FireRed script a map can reach (the companion of test_script_coverage.py, which sizes up the
commands, specials and movement actions by NAME). The LANCE bug (BUG-9f3bc477) was not a missing name: it was a name the runner has
whose ARGUMENT or a name it looks up the engine cannot give ("Unsupported source ID", "Unported trainer battle mode", "Unported step
callback", "Unsupported variable", "Unported original text placeholder/control"). Each check below reads the same reachable
scripts (test_script_coverage.coverage) and checks the argument against what the runner says it supports, read from its source.

usage: python -I tools/script_arguments_census.py            (prints the census)
       python -I tools/script_arguments_census.py -v         (every finding with its maps)
       python -I tools/script_arguments_census.py --test     (the gate: any finding fails)
"""
import json
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_script_coverage as cov  # noqa: E402
import game_data  # noqa: E402

ROOT, REF = cov.ROOT, cov.REF
FLAGS_COUNT = 0x900            # Events::default: flags: vec![0; 0x900 / 8]
SPECIAL_FLAGS = 0x4000 + 16 * 8
VARS = (0x4000, 0x4000 + 256)
SPECIAL_VARS = (0x8000, 0x8000 + 21)
STEP_CB_BUILT = {4}            # field.rs "setstepcallback": only STEP_CB_ICE


def trainer_modes_built():
    """The trainerbattle modes field.rs's runner has an arm for (the `match mode` of ScrCmd_trainerbattle)."""
    src = re.sub(r'//[^\n]*', '', (ROOT / 'src/field.rs').read_text(encoding='utf-8'))
    at = src.index('Unported trainer battle mode')
    body = src[src.rfind('match mode {', 0, at):at]
    modes = set()
    for arm in re.findall(r'^\s{20}((?:\d+\s*\|?\s*)+)=>', body, re.M):
        modes |= {int(x) for x in re.findall(r'\d+', arm)}
    return modes


def var_ok(v):
    return VARS[0] <= v < VARS[1] or SPECIAL_VARS[0] <= v < SPECIAL_VARS[1]


def flag_ok(f):
    return f < FLAGS_COUNT or 0x4000 <= f < SPECIAL_FLAGS


def text_ok(raw):
    """decode_pages' own rule: the text without the song control and the look controls holds no brace the field does not know."""
    text = re.sub(r'\{PLAY_BGM(?: |\}\{)(\w+)\}', '', raw)
    text = text.replace('{PLAYER}', '').replace('{RIVAL}', '').replace('{PLUS}', '')
    text = re.sub(r'\{STR_VAR_\d\}', '', text)
    text = re.sub(r'\{(?:FONT_\w+|COLOR [^}]*|SHADOW [^}]*|KUN|PAUSE_MUSIC|RESUME_MUSIC|PAUSE 0x[0-9A-Fa-f]+)\}', '', text)
    return '{' not in text and '}' not in text


VAR_ARGS = {  # command -> the argument positions that are variable ids (2 bytes each)
    'setvar': [0], 'addvar': [0], 'subvar': [0], 'copyvar': [0, 1], 'setorcopyvar': [0], 'compare_var_to_value': [0],
    'compare_var_to_var': [0, 1], 'specialvar': [0],
}
# command -> the argument positions that are item ids / species ids (field.rs looks each up in core.items / core.species).
ITEM_ARGS = {'additem': [0], 'removeitem': [0], 'checkitem': [0], 'checkitemspace': [0], 'checkitemtype': [0], 'givedecoration': [],
             'finditem': [0], 'bufferitemname': [1], 'bufferitemnameplural': [1], 'putitemaway': [0]}
SPECIES_ARGS = {'givemon': [0], 'setwildbattle': [0], 'seteventmon': [0], 'bufferspeciesname': [1], 'playmoncry': [0], 'checkpartymove': [],
                'showmonpic': [0], 'setmonmetlocation': []}
FLAG_ARGS = {'setflag': [0], 'clearflag': [0], 'checkflag': [0]}


def census():
    archive = json.loads(Path(game_data.data_file('field.json', ROOT)).read_text(encoding='utf-8'))
    code, handlers, texts = archive['bytes'], archive['handlers'], archive['texts']
    sizes = cov.macro_sizes()
    c = cov.coverage()
    modes_built = trainer_modes_built()
    core = json.loads((ROOT / 'data/core.json').read_text(encoding='utf-8'))
    out = {'trainer mode': {}, 'step callback': {}, 'variable': {}, 'flag': {}, 'text': {}, 'item': {}, 'species': {}, 'trainer': {}}

    def u(at, n):
        return int.from_bytes(bytes(code[at:at + n]), 'little')

    seen = set()
    for map_name, label, start in c['starts']:
        origin = (map_name, label)
        todo = [start]
        while todo:
            pc = todo.pop()
            while pc is not None and pc not in seen and pc < len(code):
                seen.add(pc)
                op = code[pc]
                name = handlers[op].replace('ScrCmd_', '')
                at = pc + 1
                if name == 'trainerbattle':
                    kind = code[at]
                    count = {0: 2, 1: 3, 2: 3, 3: 1, 4: 3, 5: 2, 6: 4, 7: 3, 8: 4, 9: 2}[kind]
                    if kind not in modes_built:
                        out['trainer mode'].setdefault(f'mode {kind}', set()).add(origin)
                    tn = u(at + 1, 2)
                    if str(tn) not in core['trainers'] and kind != 9 and tn != 0:
                        out['trainer'].setdefault(f'trainer {tn}', set()).add(origin)
                    at += 5
                    pointers = [u(at + 4 * i, 4) for i in range(count)]
                    if kind in (1, 2):
                        todo.append(pointers[2])
                    if kind in (6, 8):
                        todo.append(pointers[3])
                    for p in pointers:
                        if str(p) in texts and not text_ok(texts[str(p)]):
                            out['text'].setdefault(texts[str(p)][:60], set()).add(origin)
                    pc = at + 4 * count
                    continue
                values = []
                for size in sizes[op]:
                    values.append(u(at, size))
                    at += size
                for i in VAR_ARGS.get(name, []):
                    if i < len(values) and not var_ok(values[i]):
                        out['variable'].setdefault(f'{name} {values[i]:#x}', set()).add(origin)
                for i in FLAG_ARGS.get(name, []):
                    if i < len(values) and not flag_ok(values[i]):
                        out['flag'].setdefault(f'{name} {values[i]:#x}', set()).add(origin)
                for i in ITEM_ARGS.get(name, []):
                    if i < len(values) and values[i] and str(values[i]) not in core['items'] and values[i] < 0x4000:
                        out['item'].setdefault(f'{name} {values[i]}', set()).add(origin)
                for i in SPECIES_ARGS.get(name, []):
                    if i < len(values) and values[i] and values[i] < 0x4000 and str(values[i]) not in core['species']:
                        out['species'].setdefault(f'{name} {values[i]}', set()).add(origin)
                if name == 'setstepcallback' and values and values[0] not in STEP_CB_BUILT:
                    out['step callback'].setdefault(f'callback {values[0]}', set()).add(origin)
                for v in values:
                    if str(v) in texts and not text_ok(texts[str(v)]):
                        out['text'].setdefault(texts[str(v)][:60], set()).add(origin)
                if name in ('goto', 'call'):
                    todo.append(values[0])
                elif name in ('goto_if', 'call_if'):
                    todo.append(values[1])
                elif name in ('gotostd', 'callstd', 'gotostd_if', 'callstd_if'):
                    todo.append(archive['std'][values[-1]])
                if name in ('end', 'return', 'goto', 'gotostd'):
                    break
                pc = at
    return out


class Arguments(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.found = census()

    def test_every_trainer_battle_mode_a_script_reaches_has_an_arm(self):
        self.assertEqual(self.found['trainer mode'], {})

    def test_every_step_callback_a_script_sets_is_built(self):
        self.assertEqual(self.found['step callback'], {})

    def test_every_variable_and_flag_a_script_names_is_in_the_state(self):
        self.assertEqual((self.found['variable'], self.found['flag']), ({}, {}))

    def test_every_item_species_and_trainer_a_script_names_is_in_the_data(self):
        self.assertEqual((self.found['item'], self.found['species'], self.found['trainer']), ({}, {}, {}))

    def test_every_text_a_script_shows_has_only_controls_the_field_ports(self):
        self.assertEqual(self.found['text'], {})


if __name__ == '__main__':
    if '--test' in sys.argv:
        sys.argv.remove('--test')
        unittest.main()
    else:
        verbose = '-v' in sys.argv
        for kind, items in census().items():
            print(f'## {kind}: {len(items)} unsupported')
            for k, origins in sorted(items.items()):
                maps = sorted({m for m, _ in origins})
                print(f'- {k}: {len(maps)} maps: {", ".join(maps[:8])}')
                if verbose:
                    for m, l in sorted(origins):
                        print(f'    {m} {l}')
