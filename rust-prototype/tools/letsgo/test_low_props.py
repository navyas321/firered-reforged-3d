"""BUG-2601b098 (after #1414): a prop whose middle stands on a cell FireRed blocks stays (SF-5), and its low part hung over the open cells beside it
(Celadon's fountain rim, Fuchsia's and the Safari Zone's benches, Vermilion's harbour props). The fence rule now reaches props too: the triangles of a
prop between 0.25 m and head height over a cell one walks on (at least half of its 16 samples) are cut away; a building is left (its walls are the
model's own: a gate house's wall cut away opens a hole in the house). Made-up map, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_low_props.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

GROUND = lambda x, z: 0.0
HERE = os.path.dirname(os.path.abspath(__file__))


def piece(kind, x0, x1, z, h=0.6, name='roadbench02_area07'):
    """A slab of a piece, two faces 0.2 apart across z, rising to `h`: one part of `kind`."""
    tris = []
    for zz in (z - 0.1, z + 0.1):
        tris += [(name, ((x0, 0.0, zz), (x1, 0.0, zz), (x1, h, zz))), (name, ((x0, 0.0, zz), (x1, h, zz), (x0, h, zz)))]
    return dict(key=(kind, x0), kind=kind, tris=tris, bbox=(x0, x1, z - 0.1, z + 0.1), centre=((x0 + x1) / 2, z), low=0.0, high=h)


def test_the_low_piece_kinds_are_fences_and_props_and_nothing_a_building_is():
    assert area_rules.LOW_PIECE_KINDS == ('fence', 'prop')
    parts = [piece('fence', 0.6, 2.4, 1.0), piece('prop', 3.6, 5.4, 1.0), piece('building', 0.6, 2.4, 2.0), piece('tree', 0.6, 2.4, 3.0)]
    picked = area_rules.low_piece_parts(parts)
    assert sorted(p['kind'] for p in picked) == ['fence', 'prop']


def test_a_prop_that_runs_on_over_open_cells_is_cut_by_the_fence_rule_and_its_blocked_part_stays():
    fm = dict(tiles=['......', '.XX...', '......'])
    near, far = piece('prop', 0.6, 2.4, 1.0), piece('prop', 3.6, 5.4, 1.0)
    picked = area_rules.low_piece_parts([near, far])
    cut = area_rules.fence_cut(picked, fm, GROUND)
    assert cut and sorted(cut) == sorted(t for _, t in far['tris'])


def test_a_prop_lower_than_a_kerb_and_a_door_cells_prop_are_left():
    fm = dict(tiles=['.....', '.....', '.....'])
    assert area_rules.fence_cut(area_rules.low_piece_parts([piece('prop', 1.6, 3.4, 1.0, h=0.2)]), fm, GROUND) == []
    assert area_rules.fence_cut(area_rules.low_piece_parts([piece('prop', 1.6, 3.4, 1.0)]), fm, GROUND, free={(1, 1), (2, 1), (3, 1)}) == []


def test_the_importer_picks_the_low_pieces_and_drops_a_props_cut_triangles_too():
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.low_piece_parts(" in src
    assert "kind in area_rules.LOW_PIECE_KINDS and area_rules.tri_key(c[0], c[1], c[2]) in fence_trim" in src
    assert "FENCE_CUT_SKIP = ('route17',)" in src      # still the owner's call
