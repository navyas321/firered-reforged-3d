"""The Rocket Warehouse stands as a warehouse (made by rule; Let's Go has no building of its kind). A made-up map, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sevii_fronts  # noqa: E402
import world_fit  # noqa: E402


def made_fm():
    w, h = 10, 8
    cells = [0] * (w * h)
    for z, row in ((2, (0x2ac, 0x2ad, 0x2ad, 0x2ae)), (3, (0x2b4, 0x2b5, 0x2b5, 0x2b6)), (4, (0x2c4, 0x2e2, 0x30b, 0x2c3))):
        cells[z * w + 3:z * w + 7] = row
    return dict(tiles=['.' * w] * h, cells=cells, tilesets=['primary/general', 'secondary/sevii_islands_45'])


def test_the_warehouse_takes_the_block_firered_draws_its_door_on_the_warp(tmp_path):
    fm = made_fm()
    block = sevii_fronts.warehouse_block(fm, (5, 4))
    assert block == (3, 6, 2, 4)
    got = sevii_fronts.warehouse(str(tmp_path), 'made', block, (5, 4), lambda x, z: 0.5)
    assert got['path'] == 'letsgo/made_warehouse.glb' and got['building']
    tris = world_fit.glb_triangles(str(tmp_path / 'made_warehouse.glb'), materials=True)
    pts = [v for _, _, t in tris for v in t]
    assert (round(min(v[0] for v in pts), 1), round(max(v[0] for v in pts), 1)) == (2.5, 6.5)
    assert (round(min(v[2] for v in pts), 1), round(max(v[2] for v in pts), 1)) == (1.5, 4.5)
    assert round(min(v[1] for v in pts), 2) == 0.5 and 2.4 < max(v[1] for v in pts) < 2.7
    door = [v for _, m, t in tris if m.startswith('door') for v in t]
    assert round((min(v[0] for v in door) + max(v[0] for v in door)) / 2, 2) == 5.0
    assert sorted(os.listdir(tmp_path)) == ['made_warehouse.glb']


def test_a_house_of_another_tileset_or_another_picture_is_no_warehouse():
    fm = made_fm()
    assert sevii_fronts.warehouse_block(dict(fm, tilesets=['primary/general', 'secondary/sevii_islands_67']), (5, 4)) is None
    assert sevii_fronts.warehouse_block(fm, (1, 6)) is None


def test_the_shut_stone_door_stands_on_its_cell_and_is_named_shut(tmp_path):
    fm = dict(tiles=['XXXX', '....'], cells=[0, 0x357, 0, 0, 0, 0, 0, 0], tilesets=['primary/general', 'secondary/sevii_islands_67'])
    got = sevii_fronts.stone_doors(str(tmp_path), 'made', fm, lambda x, z: 0.0)
    assert [e['while_shut'] for e in got] == [dict(at=[1, 0], metatile=0x357)]
    pts = [v for _, _, t in world_fit.glb_triangles(str(tmp_path / 'made_stone_door_0.glb'), materials=True) for v in t]
    assert (round(min(v[0] for v in pts), 2), round(max(v[0] for v in pts), 2)) == (0.5, 1.5)
    assert 0.3 < min(v[2] for v in pts) and max(v[2] for v in pts) <= 0.53 and round(max(v[1] for v in pts), 2) == 1.3
    assert sevii_fronts.stone_doors(str(tmp_path), 'made', dict(fm, tilesets=['primary/general', 'secondary/cave']), lambda x, z: 0.0) == []
