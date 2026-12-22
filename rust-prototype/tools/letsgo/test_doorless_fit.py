"""doorless-fit (1.3.2): the town's house, sized to its block, stands on Saffron's 19 and Celadon's 9 doorless blocks (the blocks the 1.3.2 import tried it on, 21 of
which got none at its own scale). The house and the blocks are the game's own: the map data (register_areas.world) and the house read from the game's model, as the import
reads them. Skipped without the game's files (FIRERED_LETSGO_ROMFS)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import doorless_houses  # noqa: E402

BLOCKS = {
    'saffron': [(50, 53, 9, 11), (17, 20, 11, 14), (18, 21, 18, 21), (22, 25, 19, 21), (42, 45, 19, 21), (19, 23, 26, 30), (24, 28, 26, 30), (38, 42, 26, 30),
                (43, 47, 26, 30), (18, 21, 35, 38), (31, 34, 35, 38), (35, 38, 35, 38), (27, 30, 36, 38), (19, 22, 42, 44), (23, 26, 42, 44), (27, 30, 42, 44),
                (39, 42, 42, 44), (43, 46, 42, 44), (47, 50, 42, 44)],
    'celadon': [(4, 8, 5, 10), (34, 37, 8, 11), (38, 41, 8, 11), (42, 45, 8, 11), (44, 47, 18, 21), (48, 51, 18, 21), (4, 7, 25, 29), (16, 19, 26, 29), (20, 23, 30, 34)],
}


def house_of(models, imp, world_fit, maps, mid):
    """The town's house as the import finds it: its row house nearest the block, else its nearest own house (doorless_houses.source)."""
    fm = maps[mid]
    entries = world_fit.entries(fm, maps)
    own = {}
    for r in imp.plan()[mid]:
        rec = models.get(r['area'], r['model'], (r['root'][0], r['root'][1], imp.SCALE))
        _, fit = world_fit.fit_moves(rec['wparts'], fm, maps, mid, lambda *a: None, entry_list=entries, limit=imp.PAIR_REACH,
                                     spare=imp.instance_doors(models, mid, rec, lambda *a: None), own_buildings=imp.OWN_BUILDINGS)
        own.update({tuple(t): (rec, d) for d, t in fit['paired']})
    return fm, lambda box: doorless_houses.source(doorless_houses.entry_of(box), entries, own, imp.row_house_copy)


def test_every_block_takes_the_towns_house_inside_it_on_no_walked_cell(tmp_path):
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        pytest.skip('no game files (FIRERED_LETSGO_ROMFS)')
    import area_rules
    import import_letsgo_field as imp
    import register_areas
    import scenery_kinds
    import world_fit
    maps = register_areas.world()
    models = imp.Models(romfs, str(tmp_path))
    ground = lambda x, z: 0.0
    stood = {}
    for mid, boxes in BLOCKS.items():
        fm, src_of = house_of(models, imp, world_fit, maps, mid)
        found = doorless_houses.blocks(fm, world_fit.entries(fm, maps))
        assert set(boxes) <= set(found), (mid, set(boxes) - set(found))
        stood[mid] = 0
        for box in boxes:
            entry = doorless_houses.entry_of(box)
            pl = imp.doorless_copy(models, src_of(box), entry, fm, ground)
            if pl is None:
                print(mid, box, 'no house')
                continue
            ax, az = pl['axis']
            assert min(ax, az) >= imp.NARROWEST_AXIS * max(ax, az) - 1e-9 and max(ax, az) <= 1.0, (mid, box, ax, az)
            parts = [p for p in imp.building_parts(models, pl['rec'], pl['door']) if p['key'] in pl['keep']]
            vs = [v for p in parts for n, tri in p['tris'] if scenery_kinds.kind(n) != 'walk' for v in tri]
            (lx, hx), (lz, hz) = ((min(v[i] for v in vs), max(v[i] for v in vs)) for i in (0, 2))
            (sx, sz), (dx, dz) = pl['src'], pl['dst']
            x0, x1, z0, z1 = box
            inside = (dx + (lx - sx) * ax, dx + (hx - sx) * ax, dz + (lz - sz) * az, dz + (hz - sz) * az)
            assert inside[0] >= x0 - 0.51 and inside[1] <= x1 + 0.51 and inside[2] >= z0 - 0.51 and inside[3] <= z1 + 0.51, (mid, box, inside)
            assert not area_rules.placed_cells(parts, pl['src'], pl['dst'], 1.0, ground, fm, entry['cells'], kx=ax, kz=az, walked_only=True)[0]
            stood[mid] += 1
        print('%s: %d of %d blocks take a house' % (mid, stood[mid], len(boxes)))
    assert stood['saffron'] >= 19 and stood['celadon'] >= 9, stood
