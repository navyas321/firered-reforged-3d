"""BUG-2601b098: fence triangles that stand over a cell FireRed walks are cut (area_rules.fence_cut). Made-up map, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_fence_cut.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

GROUND = lambda x, z: 0.0


def rail(x0, x1, z, h=0.9):
    """A fence of two rails standing along x from x0 to x1, 0.2 apart across z (a real fence has thickness: the census counts samples in both
    directions), as one fence part."""
    tris = []
    for zz in (z - 0.1, z + 0.1):
        tris += [('roadfence01_com', ((x0, 0.0, zz), (x1, 0.0, zz), (x1, h, zz))), ('roadfence01_com', ((x0, 0.0, zz), (x1, h, zz), (x0, h, zz)))]
    return dict(key=(0, 0), kind='fence', tris=tris, bbox=(x0, x1, z - 0.1, z + 0.1), centre=((x0 + x1) / 2, z))


def test_the_setup_row_names_the_maps_whose_fences_the_lift_reaches():
    """The row's maps are the ones whose made files (the line's, 12-21) still hold fence pieces over cells FireRed walks and whose fences stand on lifted
    ground; Route 17 is never on it (FENCE_CUT_SKIP)."""
    import json
    here = os.path.dirname(os.path.abspath(__file__))
    row = json.load(open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'fences-on-lifted-ground-are-measured-where-drawn.json'), encoding='utf-8'))
    assert row['at'] == '1.2.2' and sorted(row['areas']) == ['route10', 'route15', 'route16', 'route18', 'route8']
    assert 'route17' not in row['areas']


def low_rail(x0, x1, z, y0=0.10, y1=0.22):
    """A rail box low to the ground (Route 8's lower rail runs 0.10 to 0.22 over the grass, under the census line of 0.25), as one fence part."""
    tris = []
    for zz in (z - 0.03, z + 0.03):
        tris += [('roadfence01_com', ((x0, y0, zz), (x1, y0, zz), (x1, y1, zz))), ('roadfence01_com', ((x0, y0, zz), (x1, y1, zz), (x0, y1, zz)))]
    return dict(key=(0, 1), kind='fence', tris=tris, bbox=(x0, x1, z - 0.03, z + 0.03), centre=((x0 + x1) / 2, z))

