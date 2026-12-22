"""Every FireRed thing outdoors has a piece of its own kind on its cell, and no loose piece of the model stands where FireRed has nothing (batch 6 beside
FireRed; BUG-0cf67da5, BUG-023393bd). `census` reads one map's made files; test_every_thing.py runs it over a folder of them."""
import glob
import json
import os

import area_rules
import loose_things
import low_over_walked
import scenery_kinds
import world_fit

KINDS = ('tree', 'sign', 'fence')      # FireRed's own kinds with a piece of their own; a cell of none of them takes stone or a building
SHOWN = 0.5                            # under it the game draws its own thing on the cell (world_fill::SHOWN)


def missing(fm, heights, pieces):
    """{(x, z): kind} of the FireRed tree, sign and fence cells that something claims covered while no piece of their kind stands there. `pieces`: {(x, z): the
    kinds of the model's triangles over the cell}."""
    fills = {tuple(f['cell']): f['kind'] for f in heights.get('fill', ())}
    out = {}
    for z, row in enumerate(fm['tiles']):
        for x, c in enumerate(row):
            if c != 'X' or heights['cover'][z][x] < SHOWN:
                continue
            kind = area_rules.fill_kind(fm, x, z)
            if kind in KINDS and fills.get((x, z)) != kind and kind not in pieces.get((x, z), ()):
                out[(x, z)] = kind
    return out


def census(folder, mid, fm, doors=()):
    """(missing, loose): FireRed's things with no piece, and the number of loose triangles of rocks, lamps and benches, of map `mid` of `folder`; None when the
    folder holds no height file for it."""
    path = os.path.join(folder, mid + '_height.json')
    if not os.path.exists(path):
        return None
    with open(path, encoding='utf-8') as fh:
        heights = json.load(fh)
    free = loose_things.free_cells(fm, doors)
    pieces, loose = {}, 0
    for f in sorted(glob.glob(os.path.join(folder, mid + '_*.glb'))):
        name = os.path.basename(f)[len(mid) + 1:]
        if not (name.split('.')[0].isdigit() or name in ('things.glb', 'fills.glb')) or f.endswith(low_over_walked.NOT_SCENES):
            continue
        by = {}
        for node, mat, tri in world_fit.glb_triangles(f, materials=True):
            kind = scenery_kinds.kind(mat)
            x, z = area_rules.cell_of(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
            pieces.setdefault((x, z), set()).add(kind)
            if loose_things.may_go(mat):
                by.setdefault((node, mat), []).extend(tri)
        for pos in by.values():
            loose += len(loose_things.loose(pos, list(range(len(pos))), free))
    return missing(fm, heights, pieces), loose
