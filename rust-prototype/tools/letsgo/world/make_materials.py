"""Every material setting of a Let's Go model, carried as the file holds it (2.0.0, design section 9a: none dropped).

`settings(data)` reads a .gfbmdl's materials whole: the named switches, values, colours and pictures, each picture's sampler parameters, and the
render state the material keeps in its own fields. Nothing is chosen or renamed here: what the game draws of it is the game's business, and what
it does not draw stays in the made file. A field this module does not know stops the make, named, so none is lost without a word.
"""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import gfbmdl  # noqa: E402

# A material's table: the fields read by name, and the render state by slot with each one's type (found over all 7,268 field materials).
NAMED = {0: 'name', 1: 'shader', 11: 'maps', 12: 'switches', 13: 'values', 14: 'colors', 20: 'common'}
RENDER = {2: 'i', 3: 'B', 4: 'B', 5: 'i', 6: 'i', 7: 'i', 8: 'i', 9: 'i', 10: 'i', 15: 'B', 16: 'B', 18: 'B'}
MAP_SLOTS = {0, 1, 2}                                            # sampler name, texture number, sampler parameters
SAMPLER = {0: 'I', 1: 'I', 2: 'I', 3: 'I', 4: 'f', 5: 'f'}      # parameters: 1 and 2 are the U and V wrap, 5 the mip bias
COMMON = {0, 1}                                                  # switches, values


def _set(table):
    return [i for i in range(max(table.vl - 4, 0) // 2) if table.off(i)]


def _known(table, known, what):
    strange = [i for i in _set(table) if i not in known]
    if strange:
        raise ValueError('%s has a field this maker does not carry: slot %s' % (what, ', '.join(map(str, strange))))


def _material(t, textures):
    name = t.string(0)
    _known(t, set(NAMED) | set(RENDER), 'material %s' % name)
    out = dict(name=name, shader=t.string(1), maps=[], switches={}, values={}, colors={},
               render={str(i): t.scalar(i, RENDER[i]) for i in _set(t) if i in RENDER})
    for m in t.tables(11):
        _known(m, MAP_SLOTS, 'a picture of material %s' % name)
        number = m.scalar(1, 'i', 0)
        params = m.table(2)
        if params:
            _known(params, SAMPLER, 'a sampler of material %s' % name)
        out['maps'].append(dict(slot=m.string(0), picture=textures[number] if 0 <= number < len(textures) else None,
                                sampler={str(i): params.scalar(i, SAMPLER[i]) for i in _set(params)} if params else {}))
    for key, slot, fmt in (('switches', 12, 'B'), ('values', 13, 'f')):
        for s in t.tables(slot):
            out[key][s.string(0)] = bool(s.scalar(1, fmt)) if key == 'switches' else s.scalar(1, fmt)
    for s in t.tables(14):
        out['colors'][s.string(0)] = list(s.struct_(1, 'fff') or (0.0, 0.0, 0.0))
    common = t.table(20)
    if common:
        _known(common, COMMON, 'the common block of material %s' % name)
        # A name the material sets itself keeps its own word; the common block's is beside it, never in its place.
        out['common'] = dict(switches={s.string(0): bool(s.scalar(1, 'B')) for s in common.tables(0)},
                             values={s.string(0): s.scalar(1, 'i') for s in common.tables(1)})
    return out


def settings(data):
    """Every material of the model `data`, in the file's order."""
    root = gfbmdl.T(data, struct.unpack_from('<I', data, 0)[0])
    textures = root.strings(2)
    return [_material(t, textures) for t in root.tables(6)]
