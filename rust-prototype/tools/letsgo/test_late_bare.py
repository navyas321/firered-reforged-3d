"""route12-bridge-end: the last pass marks the samples of walked cells that have no ground in the finished files and no hole mark (late_bare.py)."""
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp
import late_bare
from test_over_neighbour import glb, square

RES = 2
TILES = ['...', 'W..']


def made(ground, deck=(), standing=(), marked=()):
    """A folder with a 3 x 2 map: ground squares on `ground` cells, a bridge deck on `deck` cells, a fence on `standing` cells, hole marks on `marked` cells."""
    out = tempfile.mkdtemp()
    scenes = []
    for k, (name, cells) in enumerate((('grass01_com_soil01_com', ground), ('bridge01_com', deck), ('fence03_area02', standing))):
        if not cells:
            continue
        tris = [t for c in cells for t in square(c, 0.0)]
        src = glb(name, tris)
        dst = os.path.join(out, 'm_%d.glb' % k)
        os.replace(src, dst)
        scenes.append(dict(path='letsgo/m_%d.glb' % k))
    json.dump(dict(m=dict(scenes=scenes)), open(os.path.join(out, 'scenery.json'), 'w'))
    holes = [['0'] * (3 * RES) for _ in range(2 * RES)]
    for x, z in marked:
        for dj in range(RES):
            for di in range(RES):
                holes[z * RES + dj][x * RES + di] = '1'
    json.dump(dict(res=RES, holes=[''.join(r) for r in holes]), open(os.path.join(out, 'm_height.json'), 'w'))
    return out


def cells_of(samples):
    return sorted({(i // RES, j // RES) for j, i in samples})


def test_a_walked_cell_with_no_ground_and_no_mark_is_marked_and_the_file_written():
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)])        # the gap is cell (1, 0); cell (0, 1) is water
    got = late_bare.apply(out, 'm', dict(tiles=TILES))
    assert cells_of(got) == [(1, 0)] and len(got) == RES * RES
    holes = json.load(open(os.path.join(out, 'm_height.json')))['holes']
    assert [r[1 * RES:2 * RES] for r in holes[:RES]] == ['11'] * RES
    assert sum(r.count('1') for r in holes) == RES * RES, 'nothing else is marked'


def test_a_deck_is_ground_a_mark_stays_and_a_water_cell_is_left_out():
    out = made(ground=[(0, 0), (1, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    assert late_bare.apply(out, 'm', dict(tiles=TILES)) == []        # (2, 1) holds a deck, (0, 1) is water
    out = made(ground=[(0, 0), (1, 0), (2, 0), (1, 1)], marked=[(2, 1)])
    assert late_bare.apply(out, 'm', dict(tiles=TILES)) == []        # (2, 1) has no ground but a mark
    out = made(ground=[(0, 0), (1, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    assert [json.load(open(os.path.join(out, 'm_height.json')))['holes']] == [made_holes_zero()]


def made_holes_zero():
    return [''.join(['0'] * (3 * RES)) for _ in range(2 * RES)]


def test_a_fence_is_no_ground():
    out = made(ground=[(0, 0), (2, 0), (1, 1)], deck=[(2, 1)], standing=[(1, 0)])
    assert cells_of(late_bare.apply(out, 'm', dict(tiles=TILES))) == [(1, 0)]


def test_a_gap_a_later_pass_opens_is_found_because_the_pass_reads_the_finished_files():
    out = made(ground=[(0, 0), (1, 0), (2, 0), (1, 1)], deck=[(2, 1)])
    assert late_bare.apply(out, 'm', dict(tiles=TILES), write=False) == []
    # the later pass: it takes cell (1, 0)'s ground out of the file (a stand-in for a cut)
    os.replace(glb('grass01_com_soil01_com', [t for c in [(0, 0), (2, 0), (1, 1)] for t in square(c, 0.0)]), os.path.join(out, 'm_0.glb'))
    assert cells_of(late_bare.apply(out, 'm', dict(tiles=TILES))) == [(1, 0)]


def test_it_is_the_last_pass_of_the_water_then_walls_step(monkeypatch):
    """The import's two whole-run paths end in water_then_walls; inside it the order is the wet rules, this pass, the walls. Nothing after it changes a map's files."""
    said = []
    monkeypatch.setattr(imp, 'water_pass', lambda out, log=print, mids=None: said.append('water pass'))
    monkeypatch.setattr(late_bare, 'run', lambda out, mids, maps_, log=print: said.append('late bare'))
    monkeypatch.setattr(imp, 'write_walls', lambda out, mids, log=print: said.append('walls'))
    monkeypatch.setattr(imp, 'world', lambda: {})
    imp.water_then_walls('x', None, log=lambda *a: None)
    assert said == ['water pass', 'late bare', 'walls']
