"""ledge-stepped-edges, on the made gates themselves: the seven outdoor cave doors. Reads the gates' meshes from the made files the line's folder holds
(FB/playtest-install-1.3.3, read only) and is skipped where they are not there (CI)."""
import json
import os
import pathlib

import pytest

import gate_opening as go
import stand_in

CELLS = [('route23', (5, 28)), ('route23', (18, 28)), ('route10', (8, 19)), ('route4', (32, 5)), ('route11', (6, 7)), ('route20', (60, 8)),
         ('route20', (72, 14))]


def made_folder():
    for up in pathlib.Path(__file__).resolve().parents:
        got = up / 'playtest-install-1.3.3' / 'assets' / 'letsgo'
        if got.is_dir():
            return got
    return None


def gate_of(folder, mid, cell):
    """The triangles of the gate standing on `cell`, the black doorway left out."""
    with open(folder / 'scenery.json', encoding='utf-8') as f:
        scenes = json.load(f)[mid]['scenes']
    for scene in scenes:
        path = folder / os.path.basename(scene['path'])
        if not scene.get('building'):
            continue
        if not path.exists():
            pytest.skip('%s is not in the folder' % path.name)
        faces = stand_in.glb_faces(str(path))
        if not any(m.startswith('cavegate') for m, *_ in faces):
            continue
        tris = [t for m, t, *_ in faces if m != go.DARK]
        xs, zs = [p[0] for t in tris for p in t], [p[2] for t in tris for p in t]
        if min(xs) <= cell[0] <= max(xs) and min(zs) - 1.5 <= cell[1] <= max(zs) + 1.5:
            return tris
    raise AssertionError('%s %s: no gate mesh stands on the cell' % (mid, cell))


@pytest.mark.parametrize('mid,cell', CELLS)
def test_the_floor_under_a_made_gate_runs_to_its_outer_faces_in_straight_edges(mid, cell):
    folder = made_folder()
    if folder is None or not (folder / 'scenery.json').exists():
        pytest.skip("no made files (playtest-install-1.3.3)")
    tris = gate_of(folder, mid, cell)
    op = go.opening_of(tris, cell, 'down')
    assert op is not None, 'no two posts either side of the door'
    xs = [p[0] for t in tris for p in t]
    assert op['foot'] == (min(xs), max(xs)) and op['foot'][0] < op['lat'][0] <= cell[0] <= op['lat'][1] < op['foot'][1], op
    res = 4
    wide, deep = (cell[0] + 8) * res, (cell[1] + 8) * res
    mark = [[False] * wide for _ in range(deep)]
    grid = [[0.0] * wide for _ in range(deep)]
    laid = go.lay_floor(mark, grid, op, 1.0, res, lambda x, z: False)
    rows = {}
    for i, j in laid:
        rows.setdefault(j, set()).add(i)
    assert rows and len({frozenset(r) for r in rows.values()}) == 1, 'every row of the floor has the same two ends'
    cols = next(iter(rows.values()))
    assert cols == set(range(min(cols), max(cols) + 1)), 'no gap across'
    for edge, side in ((min(cols), op['foot'][0]), (max(cols), op['foot'][1])):
        assert abs((edge + 0.5) / res - 0.5 - side) < 1 / res, (edge, side)
