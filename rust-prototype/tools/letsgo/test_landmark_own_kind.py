"""landmark-own-kind (BUG-b1b82934): a way into a Mart, the Game Corner or the Trainer Tower takes a building of its own kind first, whichever town it stands in,
and another kind's only when none of its own fits. Made records of the real doors (model, node, centre, the walls they are set in)."""
import import_letsgo_field as imp

SHOP, DAY_CARE = ('town003_00', 'doorway_01_shop'), ('road005_00', 'doorway_01_shop_0010')
GAME_CORNER, TOWER = ('town007_00', 'doorway'), ('town005_00', 'tower005_00_018')
DOORS = {   # model: [(node, kind by name, walls, centre)]
    'town003_00': [('doorway_01_shop', 'shop', 'shop', (30.0, 20.0))],
    'road005_00': [('doorway_01_shop_0010', 'shop', None, (12.0, 15.0))],
    'town002_00': [('town002_00_doorway', 'house', None, (10.0, 10.0))],
    'town007_00': [('doorway', 'house', None, (36.4, 32.9)), ('doorway', 'house', None, (33.5, 21.1))],
    'town005_00': [('doorway_grp', 'house', None, (9.0, 17.9)), ('tower005_00_018', None, None, (18.8, 1.1))],
}


class Models:
    cache = {}

    def stand_in(self, area, name, root):
        return dict(name=name, doors=[dict(node=n, kind=k, walls=w, centre=c, opening='down') for n, k, w, c in DOORS.get(name, [])])

    def lighten(self, rec):
        pass


def first(entry, here, area='none'):
    md = dict(rec=dict(name='none', doors=[]), area=area, row=dict(model='none', map=here), fit=dict(unmatched_door_list=[]))
    got = imp.candidates(Models(), [md], entry)
    return [(r['name'], d['node'], round(d['centre'][0], 1)) for r, d, *_ in got], got


def test_fuchsias_mart_takes_a_mart_and_the_day_care_house_comes_last():
    entry = dict(at=(11.0, 15.0), kind='shop', map='fuchsia_city_mart', cells=[(11, 15)])
    names, got = first(entry, 'fuchsia', area='area04')      # (the Day Care house's area: the order alone put it first)
    assert [n[:2] for n in names] == [SHOP, DAY_CARE], names
    assert [imp.of_its_kind(r, d, entry) for r, d, *_ in got] == [True, False]


def test_two_islands_game_corner_takes_celadons():
    entry = dict(at=(39.0, 9.0), kind='house', map='two_island_game_corner', cells=[(39, 9)])
    names, _ = first(entry, 'two_island')
    assert names[0] == GAME_CORNER + (33.5,), names


def test_the_trainer_tower_takes_lavenders_tower_though_its_door_is_of_no_kind():
    entry = dict(at=(58.0, 7.0), kind='house', map='trainer_tower_lobby', cells=[(58, 7)])
    names, _ = first(entry, 'seven_island_trainer_tower')
    assert names[0] == TOWER + (18.8,), names


def test_a_house_takes_no_tower():
    names, _ = first(dict(at=(1.0, 1.0), kind='house', map='pallet_house', cells=[(1, 1)]), 'pallet')
    assert TOWER not in [n[:2] for n in names], names


def test_a_house_never_takes_a_landmarks_door_and_the_landmarks_own_entry_does(monkeypatch):
    rec = dict(name='town008_00')
    monkeypatch.setattr(imp, 'walls_kind', lambda door, parts: door['made_of'])
    bars = imp.house_bars(type('M', (), {'aparts': lambda self, r: []})(), rec)
    mart, house = dict(node='town008_00_doorway', centre=(22.5, 21.2), made_of='shop'), dict(node='town008_00_doorway', centre=(33.9, 32.8), made_of=None)
    assert bars(mart, dict(kind='house', map='fuchsia_house1')) and bars(mart, dict(kind='hut', map='a_hut'))
    assert not bars(mart, dict(kind='shop', map='fuchsia_city_mart')) and not bars(house, dict(kind='house', map='fuchsia_house1'))
    tower = dict(node='tower005_00_018', centre=(18.8, 1.1), made_of=None)
    assert imp.house_bars(type('M', (), {'aparts': lambda self, r: []})(), dict(name='town005_00'))(tower, dict(kind='house', map='lavender_town_house1'))
    assert not imp.house_bars(type('M', (), {'aparts': lambda self, r: []})(), dict(name='town005_00'))(tower, dict(kind='house', map='pokemon_tower_1f'))


def test_fuchsia_as_the_games_files_draw_it(tmp_path):
    import os
    import pytest
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        pytest.skip('no game files (FIRERED_LETSGO_ROMFS)')
    import register_areas
    import world_fit
    maps = register_areas.world()
    fm = maps['fuchsia']
    entries = world_fit.entries(fm, maps)
    models = imp.Models(romfs, str(tmp_path))
    mds, owned, shop_entry = [], set(), None
    for r in imp.plan()['fuchsia']:
        rec = models.get(r['area'], r['model'], (r['root'][0], r['root'][1], imp.SCALE))
        _, fit = world_fit.fit_moves(rec['wparts'], fm, maps, 'fuchsia', lambda *a: None, entry_list=entries, limit=imp.PAIR_REACH,
                                     spare=imp.instance_doors(models, 'fuchsia', rec, lambda *a: None), bars=imp.house_bars(models, rec), own_buildings=imp.OWN_BUILDINGS)
        for d in list(fit['unmatched_door_list']) + [d for d, _ in fit['paired']]:
            d['walls'], d['kind'] = imp.walls_kind(d, models.aparts(rec)), imp.wall_kind(d, models.aparts(rec))
        for d, tile in fit['paired']:
            if tuple(tile) == (28.0, 16.0):
                assert d['walls'] != 'shop', (d['centre'], d.get('node'))
        mds.append(dict(rec=rec, area=r['area'], row=r, fit=fit))
        owned |= {imp.door_key(rec, d) for d, _ in fit['paired']}
    shop_entry = next(e for e in entries if tuple(e['at']) == (11.0, 15.0))
    got = imp.candidates(models, mds, shop_entry, None, fm, owned)
    rec, door = got[0][0], got[0][1]
    assert rec['name'] == 'town008_00' and door['walls'] == 'shop', (rec['name'], door['node'], door['centre'])
