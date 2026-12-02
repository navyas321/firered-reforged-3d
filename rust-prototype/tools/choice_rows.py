"""The two readings tools/import_core.py makes of FireRed's script lists (choice_list.rs, LP-1 and LP-2), kept apart so a test
(tools/test_import_choice_lists.py) can run them on made-up text.

active_lines: the lines a build keeps of a source that has #if defined(X), #elif defined(X), #if REVISION >= 0xA, #else and
#endif. Any other condition or directive fails the import: a list is never read by a guess.

split_row: a row's two texts. FireRed moves the pen with {CLEAR_TO 0xNN} to line up a price or the coins; the text before
it is the row's left text and the text after it the right one. {FONT_SMALL} is dropped (the game's fonts are its own) and each
part is trimmed (FireRed pads numbers with spaces to line them up). Any other code in a row fails the import: no row is ever
shown with a brace in it.
"""
import re


def active_lines(text, defined, passthrough=()):
    out, stack = [], []  # each open #if: [this branch is kept, a branch of it was already kept]
    for line in text.splitlines():
        word = line.strip()
        if word.startswith('#') and not word.startswith(passthrough):
            if word.startswith('#if') or word.startswith('#elif'):
                found = re.fullmatch(r'#(?:el)?if\s+(?:defined\((\w+)\)|(REVISION\s*>=\s*0xA))', word)
                assert found, f'a condition the importer does not know: {word}'
                value = (found[1] in defined) if found[1] else (defined['REVISION'] >= 0xA)
                if word.startswith('#if'):
                    stack.append([value, value])
                elif stack[-1][1]:
                    stack[-1][0] = False
                else:
                    stack[-1] = [value, value]
            elif word == '#else':
                stack[-1] = [not stack[-1][1], True]
            elif word == '#endif':
                stack.pop()
            else:
                raise AssertionError(f'a directive the importer does not know: {word}')
            continue
        if all(top[0] for top in stack):
            out.append(line)
    assert not stack, 'an #if with no #endif'
    return '\n'.join(out)


def firered_text(text):
    """The FireRed build's text of a pokefirered source that holds both versions (#if defined(FIRERED) ... #elif
    defined(LEAFGREEN) ... #endif): the LeafGreen side is never read (BL-3254: a regex over the raw text read both
    sides of Dugtrio's learnset and took the last of Deoxys's two). #define lines pass through; any other directive
    fails the import."""
    return active_lines(text, {'FIRERED': 1, 'REVISION': 0}, ('#define',))


def firered_deoxys_base(pokemon_c):
    """FireRed's DEOXYS base stats: CalculateMonStats takes them from pokemon.c's sDeoxysBaseStats (GetDeoxysStat, the
    ATTACK forme in a FireRed build), not from species_info.h, which holds the normal forme. Read with the same
    `#if defined(FIRERED)` rule as the learnsets; returns the species_info.h field names (baseHP ... baseSpDefense)."""
    at = pokemon_c.index('sDeoxysBaseStats[]')
    block = pokemon_c[pokemon_c.rindex('#if defined(FIRERED)', 0, at):pokemon_c.index('#endif', at) + len('#endif')]
    stats = dict(re.findall(r'\[STAT_(\w+)\]\s*=\s*(\d+)', firered_text(block)))
    names = {'HP': 'baseHP', 'ATK': 'baseAttack', 'DEF': 'baseDefense', 'SPEED': 'baseSpeed', 'SPATK': 'baseSpAttack', 'SPDEF': 'baseSpDefense'}
    assert set(stats) == set(names), stats
    return {names[k]: int(v) for k, v in stats.items()}


def split_row(text, label):
    parts = re.split(r'\{CLEAR_TO 0x[0-9A-Fa-f]+\}', text)
    assert len(parts) <= 2, f'{label}: more than one {{CLEAR_TO}} in the row {text!r}'
    parts = [part.replace('{FONT_SMALL}', '').strip() for part in parts]
    for part in parts:
        assert '{' not in part and '}' not in part and '\\' not in part, f'{label}: a code in the row {text!r}'
    return dict(left=parts[0], right=parts[1] if len(parts) == 2 else '')
