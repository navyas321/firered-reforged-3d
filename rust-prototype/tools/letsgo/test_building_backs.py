"""BUILDING-BACKS-1221: the back ways in and the donor building of a way in with none (the openings themselves are block_fit's: test_block_fit.py)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_cut_over_cells import made_building, read_tris

FACE = (6.0, 3.5)      # a south arrow at (6, 3): the face it walks into
SIDE = 'down'


def moved(tris, dz):
    return [tuple((x, y, z - dz) for x, y, z in tri) for tri in tris]


def _two_arrow_map():
    """A 8 x 6 map: a south arrow warp (0x65) on (3, 3) and (4, 3); the entry's cells are those two."""
    w, h = 8, 6
    behaviours = [0] * (w * h)
    behaviours[3 * w + 3] = behaviours[3 * w + 4] = 0x65
    return dict(tiles=['.' * w] * h, behaviors=behaviours), dict(at=(3.5, 3.0), kind='house', cells=[(3, 3), (4, 3)], map='room')


def test_an_opening_two_arrows_wide_is_centred_between_them():
    import import_letsgo_field as imp
    fm, e = _two_arrow_map()
    o = imp.back_opening(fm, e)
    assert o['side'] == 'down' and o['cells'] == [(3, 3), (4, 3)]
    assert o['face'] == (3.5, 3.5)      # the middle of the two arrows' faces: one frame, both cells walk into it
    one = dict(e, cells=[(3, 3)])
    assert imp.back_opening(fm, one)['face'] == (3.0, 3.5) and imp.back_opening(fm, one)['cells'] == [(3, 3)]


def test_a_way_in_with_no_host_takes_the_building_of_the_rooms_other_way_in():
    """Structure only (the importer needs the game's files to run): the donor is looked for among the other maps' own entries that lead to the same room, taken whole at
    scale 1 with its rear wall on the face, its door and sign left out, nothing made when there is none."""
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "def make_donor_of(e_o, o_):" in src
    assert "e2['map'] != e_o['map']" in src and "door_d['opening'] != side_o" in src
    assert "scale=1.0, dy=dy_d, src=src_d, dst=o_['face'], axis=None" in src
    assert "got = make_donor_of(e_o, o_)" in src


def _donor_body():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    i = src.index('    def make_donor_of(e_o, o_):')
    return src[i:src.index('    for e_o in all_entries:      # a back way in', i)]


def test_the_donor_is_never_read_from_a_manifest_another_map_wrote():
    """The donor's building comes from the world table, the plan and Let's Go's files (paired_doors), not from the entry another map's import wrote to scenery.json:
    that file does not hold Fuchsia's entry on a first install, or when the maps are made side by side, and holds the old one on an update."""
    body = _donor_body()
    assert 'scenery.json' not in body.split('"""', 2)[2] and "held[" not in body and "held =" not in body
    assert 'paired_doors(models, maps, mid2)' in body


def test_the_donors_building_is_the_same_whatever_scenery_json_holds(tmp_path, monkeypatch):
    """No scenery.json, one that lacks Fuchsia, one whose Fuchsia entry is out of date: the pairing is the same each time, and no manifest is opened."""
    import builtins
    import json
    import world_fit
    import import_letsgo_field as imp
    row = dict(map='fuchsia', area='area02', model='town008_00', cave=False, band=[0, 8, 0, 6], root=[0.0, 0.0])
    fm = dict(tiles=['.' * 8] * 6, connections=[])
    maps = {'fuchsia': fm}
    entry = dict(at=(3.0, 2.0), kind='house', cells=[(3, 2)], map='room')

    class Rec(dict):
        pass

    class Models:
        cache = {}

        def get(self, area, name, root, lane=None, log=print):
            return Rec(wparts=['parts'], doors=[], name=name, root=root)

        def lighten(self, rec):
            pass

    monkeypatch.setattr(imp, 'plan', lambda: {'fuchsia': [row]})
    monkeypatch.setattr(imp, 'instance_doors', lambda *a, **k: [])
    monkeypatch.setattr(world_fit, 'entries', lambda fm_, maps_: [entry])
    monkeypatch.setattr(world_fit, 'fit_moves', lambda parts, fm_, maps_, mid, log, entry_list=None, **k: (None, dict(paired=[(dict(node='safari_door'), entry['at'])] if entry_list else [])))
    real_open = builtins.open

    def guarded(path, *a, **k):
        assert 'scenery.json' not in str(path), 'a manifest was opened: %s' % path
        return real_open(path, *a, **k)
    monkeypatch.setattr(builtins, 'open', guarded)
    got = []
    for held in (None, {'other': {}}, {'fuchsia': {'fit': {'buildings': [dict(tile=[3.0, 2.0], own=True, model='old_model', door='old_door')]}}}):
        if held is not None:
            real_open(str(tmp_path / 'scenery.json'), 'w').write(json.dumps(held))
        got.append(imp.paired_doors(Models(), maps, 'fuchsia'))
    assert got[0] == {(3.0, 2.0): (row, 'safari_door')}
    assert got[0] == got[1] == got[2]


