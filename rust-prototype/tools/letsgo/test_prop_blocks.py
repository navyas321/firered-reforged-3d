"""D-1020: a solid Let's Go prop over cells FireRed lets one walk blocks them (prop_blocks.py).

The tests run anywhere: Celadon City's real FireRed map (world.json) and a fountain of the size and place Let's Go draws it (celadon_12.glb:
x 11.05 to 14.45, z 18.55 to 21.95, rim 0.65 high, water at ground), made here as a ring and a disc.
usage: python test_prop_blocks.py   (or pytest)
"""
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import prop_blocks, register_areas, world_fit  # noqa: E402

FOUNTAIN = 'fountain01_area06|fountain01'


def fountain(cx, cz, r_in, r_out, material=FOUNTAIN, n=12):
    tris = []
    for i in range(n):
        a0, a1 = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n

        def p(r, a, y):
            return (cx + r * math.cos(a), y, cz + r * math.sin(a))
        tris.append((material, (p(0, a0, 0.02), p(r_in, a0, 0.02), p(r_in, a1, 0.02))))
        tris.append((material, (p(r_in, a0, 0.65), p(r_out, a0, 0.65), p(r_in, a1, 0.65))))
        tris.append((material, (p(r_in, a1, 0.65), p(r_out, a0, 0.65), p(r_out, a1, 0.65))))
    return tris


def celadon():
    return register_areas.world()['celadon']


def test_celadons_fountain_blocks_the_three_cells_firered_lets_walk():
    fm = celadon()
    found = prop_blocks.prop_blocks(fm, fountain(12.75, 20.25, 1.25, 1.7))
    assert [(x, z) for x, z, _, _ in found] == [(12, 21), (13, 21), (14, 21)]
    assert all(m == FOUNTAIN and s >= prop_blocks.BLOCK_SHARE for _, _, m, s in found)


def test_cells_under_the_share_and_the_cells_firered_blocks_are_not_listed():
    fm = celadon()
    cells = {(x, z) for x, z, _, _ in prop_blocks.prop_blocks(fm, fountain(12.75, 20.25, 1.25, 1.7))}
    share = prop_blocks.covered_share([t for _, t in fountain(12.75, 20.25, 1.25, 1.7)])
    for under in [(11, 20), (13, 22), (12, 22)]:          # the rim's edge: under half of the cell
        assert 0 < share[under] < prop_blocks.BLOCK_SHARE and under not in cells
    for firered in [(12, 19), (13, 20), (14, 20)]:        # FireRed's own basin cells: already blocked, not listed again
        assert share[firered] >= prop_blocks.BLOCK_SHARE and not prop_blocks.firered_walkable(fm, *firered) and firered not in cells


def test_a_material_that_is_no_fountain_blocks_nothing():
    assert prop_blocks.prop_blocks(celadon(), fountain(12.75, 20.25, 1.25, 1.7, material='tile01_paving')) == []


def test_the_file_is_written_with_the_cells_and_the_log_names_the_prop(tmp_path, monkeypatch):
    out = str(tmp_path)
    monkeypatch.setattr(world_fit, 'glb_triangles', lambda path, materials=False, pictures=False: [('n', m, t) for m, t in fountain(12.75, 20.25, 1.25, 1.7)])
    lines = []
    cells = prop_blocks.write_blocks(out, 'celadon', {'scenes': [{'path': 'letsgo/celadon_12.glb'}]}, celadon(), lines.append)
    assert cells == [[12, 21], [13, 21], [14, 21]]
    saved = json.load(open(os.path.join(out, 'celadon_blocks.json'), encoding='utf-8'))
    assert saved['cells'] == cells and [b['material'] for b in saved['by']] == [FOUNTAIN] * 3
    assert len(lines) == 3 and all(FOUNTAIN in l and 'D-1020' in l for l in lines)


def test_a_map_with_no_such_cell_gets_no_file(tmp_path, monkeypatch):
    out = str(tmp_path)
    monkeypatch.setattr(world_fit, 'glb_triangles', lambda path, materials=False, pictures=False: [('n', m, t) for m, t in fountain(12.75, 20.25, 1.25, 1.7)])
    shut = dict(celadon(), cells=[0x0c00] * len(celadon()['cells']))   # a map FireRed blocks everywhere the prop stands
    lines = []
    assert prop_blocks.write_blocks(out, 'celadon', {'scenes': [{'path': 'letsgo/celadon_12.glb'}]}, shut, lines.append) == []
    assert not os.path.exists(os.path.join(out, 'celadon_blocks.json')) and lines == []
