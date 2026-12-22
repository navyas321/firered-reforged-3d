"""Review of #1703: a sliced placement (`slice`, two widths) and D-1152's pinned one (`cut`, walked cells) are two keys, and each goes to its end; a slice
never takes a door or a landmark's place.
usage: python -m pytest test_sliced_and_pinned.py"""
import import_letsgo_field as imp
from test_block_fit import _glb, _house, _walls

FM = dict(tiles=['........'] * 8, behaviors=[0] * 64)


def _placed(monkeypatch, pl):
    """`pl` through rule B and the file writer."""
    monkeypatch.setattr(imp, 'building_parts', lambda models, rec, d: [dict(key=1, tris=[('wall', ((0.0, 0.0, 0.0), (1.0, 1.0, 0.0), (1.0, 1.0, 1.0)))])])
    monkeypatch.setattr(imp.area_rules, 'building_over_walked', lambda *a, **k: dict(off=set(), slide=None, left=[]))
    pl = imp.over_walked_building(pl, dict(name='m'), dict(opening='down', node='n'), dict(cells=[(1, 1)], at=(1, 1)), FM, None, None, 'mid', lambda s: None)
    rec = dict(root=(0.0, 0.0), wparts=[], tmp='', texdir='')
    imp.convert_placed(pl, rec, 'x.glb', lambda *a, **k: {})
    return pl


def test_a_sliced_and_a_pinned_placement_both_go_to_their_end(monkeypatch):
    sliced = []
    monkeypatch.setattr(imp, 'cut_to_block', lambda path, pl: sliced.append(pl['slice']))
    base = dict(keep={1}, scale=1.0, dy=0.0, src=(0.0, 0.0), dst=(2.0, 2.0))
    _placed(monkeypatch, dict(base, slice=(2.0, 0.08)))
    _placed(monkeypatch, dict(base, cut=((6, 4), (7, 4))))
    assert sliced == [(2.0, 0.08)]


def test_no_small_house_takes_a_landmarks_place():
    for name in ('celadon_game_corner', 'celadon_dept_store_1f', 'silph_co_1f', 'pokemon_mansion_1f', 'lab', 'pokemon_tower_1f'):
        assert imp.keeps_its_own(dict(map=name, kind='house'), [1]), name
    assert imp.keeps_its_own(dict(map='route2_house', kind='house'), [1, 2])
    assert not imp.keeps_its_own(dict(map='route2_house', kind='house'), [1])


def test_a_slice_never_takes_a_door(tmp_path):
    path = _glb(tmp_path / 'c.glb', _house(0.0, 6.0, 0.0, 4.0))
    before = _walls(path)
    assert imp.block_fit.split(path, 0, 3.0, [(3.0, 4.0)]) == 0.0
    assert _walls(path) == before
    assert imp.block_fit.split(path, 0, 1.0, [(1.0, 4.0)]) == 1.0
