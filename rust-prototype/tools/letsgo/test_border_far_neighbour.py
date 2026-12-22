"""Import clock 1.3.1: a neighbour none of whose cells lies inside a file's own extent cannot change a byte of it: the border pass does not ask the file about it (no read, no cut).
A neighbour with a cell inside is cut as ever, and the bytes left are the same as with every neighbour asked. Made-up map and file, real cuts, no game files."""
import json
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import over_neighbour  # noqa: E402
import wet_rules  # noqa: E402
from test_cut_ground_arrays import made  # noqa: E402

CELLS = {'near': {(3, 0): -1.0, (4, 0): -1.0}, 'far': {(500, 0): -1.0, (700, 5): -1.0}, 'far2': {(-300, 2): -1.0}}


REAL_EXTENT = imp.file_extent


def run(tmp, monkeypatch, with_extent):
    src = made()
    out = str(tmp)
    shutil.copy(src, os.path.join(out, 'a_0.glb'))
    json.dump({}, open(os.path.join(out, 'a_height.json'), 'w'))
    maps_ = {'a': dict(tiles=['.'], connections=[dict(map='near')]), 'near': dict(tiles=['.'], connections=[]), 'far': dict(tiles=['.'], connections=[]), 'far2': dict(tiles=['.'], connections=[])}
    monkeypatch.setattr(imp, 'MAPS', {})
    monkeypatch.setattr(imp, 'pool_maps', lambda: maps_)
    monkeypatch.setattr(over_neighbour, 'Heights', lambda out_: type('H', (), {'get': lambda self, m: {}})())

    def levels(fm, maps, heights, owners=None):
        for nb in ('near', 'far', 'far2'):
            for c in CELLS[nb]:
                owners[c] = nb
        return {c: lv for nb in ('near', 'far', 'far2') for c, lv in CELLS[nb].items()}
    monkeypatch.setattr(over_neighbour, 'levels', levels)
    monkeypatch.setattr(over_neighbour, 'unconnected_levels', lambda *a, **k: {})
    monkeypatch.setattr(imp, 'file_extent', REAL_EXTENT if with_extent else (lambda path: None))
    asked = []
    real = wet_rules.cut_ground
    monkeypatch.setattr(wet_rules, 'cut_ground', lambda path, sub, *a, **k: asked.append(sorted(sub)) or real(path, sub, *a, **k))
    imp.border_unit((out, 'a', [dict(path='a_0.glb', building=False)]))
    return open(os.path.join(out, 'a_0.glb'), 'rb').read(), asked


def test_a_far_neighbour_is_not_asked_and_the_bytes_are_the_same(tmp_path, monkeypatch):
    (tmp_path / 'x').mkdir()
    (tmp_path / 'y').mkdir()
    every = run(tmp_path / 'x', monkeypatch, False)
    some = run(tmp_path / 'y', monkeypatch, True)
    assert every[0] == some[0], 'the bytes left are the same'
    assert len(every[1]) > len(some[1]) and all(c[0] < 10 for sub in some[1] for c in sub), (every[1], some[1])
    assert any((3, 0) in sub for sub in some[1]), 'the near neighbour is cut as ever'
