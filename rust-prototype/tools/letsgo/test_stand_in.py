"""Maps batch 4: every map that wants a stand-in has a donor, and the table's donors are real Let's Go field models.
usage: python test_stand_in.py (or pytest). The census test is skipped without data/world.json (or FIRERED_WORLD_JSON); the
RomFS test without FIRERED_LETSGO_ROMFS."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stand_in as S  # noqa: E402


def fm(i, tilesets, typ, indoor=False):
    return dict(id=i, tilesets=tilesets, map_type=typ, indoor=indoor)


def test_the_choice_is_by_tileset_and_type_only():
    assert S.donor(fm('a', ['primary/general', 'secondary/sevii_islands_45'], 'MAP_TYPE_TOWN'))['donors'][0] == 'area02/town009_00'
    assert S.donor(fm('b', ['primary/general', 'secondary/cave'], 'MAP_TYPE_UNDERGROUND'))['cave'] is True
    assert S.donor(fm('c', ['primary/general', 'secondary/fuchsia_city'], 'MAP_TYPE_ROUTE'))['donors'] == ['area02/town008_00']
    assert S.donor(fm('d', ['primary/general', 'secondary/unheard_of'], 'MAP_TYPE_ROUTE')) is None


def test_who_wants_a_stand_in():
    have = {'pallet'}
    assert not S.wants_stand_in(fm('pallet', ['primary/general', 'secondary/pallet_town'], 'MAP_TYPE_TOWN'), have)
    assert S.wants_stand_in(fm('one_island', ['primary/general', 'secondary/sevii_islands_123'], 'MAP_TYPE_TOWN'), have)
    assert S.wants_stand_in(fm('h', ['primary/general', 'secondary/island_harbor'], 'MAP_TYPE_INDOOR', True), have)
    assert not S.wants_stand_in(fm('house', ['primary/building', 'secondary/generic_building_2'], 'MAP_TYPE_INDOOR', True), have)


def test_every_donor_is_named_area_slash_model():
    t = S.table()
    for r in t['rules'] + list(t['by_map'].values()):
        assert r['donors'] and all(d.count('/') == 1 for d in r['donors']), r


def test_every_map_that_wants_one_has_a_donor():
    path = os.environ.get('FIRERED_WORLD_JSON') or os.path.join(S.ROOT, 'data', 'world.json')
    if not os.path.exists(path):
        try:
            import pytest
            pytest.skip('no data/world.json')
        except ImportError:
            print('skipped: no data/world.json')
            return
    import json
    rows = S.census(json.load(open(path, encoding='utf-8'))['maps'])
    assert rows and not [m for m, r in rows if r is None], [m for m, r in rows if r is None]


def test_the_donor_models_exist_in_the_romfs():
    rom = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not rom:
        try:
            import pytest
            pytest.skip('FIRERED_LETSGO_ROMFS is not set')
        except ImportError:
            print('skipped: no RomFS')
            return
    t = S.table()
    for r in t['rules'] + list(t['by_map'].values()):
        for d in r['donors']:
            area, model = d.split('/')
            assert os.path.exists(os.path.join(rom, 'bin', 'archive', 'field', area, model + '.gfpak')), d


if __name__ == '__main__':
    test_the_choice_is_by_tileset_and_type_only()
    test_who_wants_a_stand_in()
    test_every_donor_is_named_area_slash_model()
    test_every_map_that_wants_one_has_a_donor()
    test_the_donor_models_exist_in_the_romfs()
    print('ok')
