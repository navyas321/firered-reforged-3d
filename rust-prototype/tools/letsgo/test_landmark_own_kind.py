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
