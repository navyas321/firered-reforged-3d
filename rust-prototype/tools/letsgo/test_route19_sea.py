"""Route 19's sea (SV-8, row five-maps-have-no-letsgo-water-material): Let's Go's road019_00 draws no sea, so Route 19 lies on area02's sea_00
(the sheet Route 20 stands on), laid where that sea covers every one of the map's 1188 water cells (at its own root four stay uncovered). Read from the real files of your own
Let's Go copy (FIRERED_LETSGO_ROMFS); with none set the test says so and passes nothing (the importer needs the game's files).
usage: python test_route19_sea.py   (or pytest)
"""
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stand_in  # noqa: E402


def test_route19_names_the_sea_it_lies_on():
    assert stand_in.SEAS['route19'] == ('area02', 'sea_00')
    # the other four maps of the row are not named: they keep today's look
    for mid in ('icefall_cave_back', 'icefall_cave_entrance', 'navel_rock_base', 'safari_zone_center'):
        assert mid not in stand_in.SEAS


def test_the_laid_sea_covers_every_water_cell_of_route19_and_its_own_root_leaves_four():
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        print('skipped: FIRERED_LETSGO_ROMFS is not set')
        return
    import area_rules
    import import_letsgo_field as field
    import terrain

    class Models(field.Models):
        def texdir(self, area):          # the test reads geometry only: no picture is exported
            return os.path.join(self.work, 'tex', area)

    with tempfile.TemporaryDirectory() as work:
        models = Models(romfs, work)
        fm = field.world()['route19']
        w, h = len(fm['tiles'][0]), len(fm['tiles'])
        wet = area_rules.cells_of(fm, 'W')
        assert len(wet) == 1188
        row = next(r for r in field.plan()['route19'])
        assert (row['area'], row['model']) == ('area02', 'road019_00')
        # road019_00 draws no sea: no material of it is a sea or a wave (its searock02_com is a rock the sea carries)
        own = models.get('area02', 'road019_00', tuple(row['root']) + (field.SCALE,))
        assert not [m['name'] for m in own['m']['materials'] if m['name'] and ('sea_' in m['name'] or 'wave' in m['name'])]
        sea, root = field.sevii_sea('route19', fm, models, 'area02')
        assert sea == ('area02', 'sea_00')
        # the sea at its own root, area02's frame, in the same tiles as the map
        rec = models.get('area02', 'sea_00', root)
        mask = terrain.water_mask([rec['m']], root, w, h, 1)
        missing = [(x, z) for x, z in wet if not mask[z][x]]
        assert missing == [], missing
        # at Route 19's own root the same sheet leaves four of them uncovered (why the sea is laid where the search puts it)
        at_row = models.get('area02', 'sea_00', (row['root'][0], row['root'][1], field.SCALE))
        mask = terrain.water_mask([at_row['m']], (row['root'][0], row['root'][1], field.SCALE), w, h, 1)
        assert len([1 for x, z in wet if not mask[z][x]]) == 4


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
