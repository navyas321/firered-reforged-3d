"""C33, C34: buildings that touch are still each on their own door (cut between doors that lead to different places).
Hand-made parts and doors, pure Python: no game file is read.
usage: python test_town_doors.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402


def part(key, x0, x1, z0, z1, kind='building'):
    return dict(key=key, kind=kind, bbox=(x0, x1, z0, z1))


def door(node, cx, z, parts):
    return dict(node=node, centre=(cx, z), bbox=(cx - 0.5, cx + 0.5, z - 0.4, z + 0.4), parts=parts, opening='down', kind='house')


class Models:
    def __init__(self, parts):
        self.parts = parts

    def aparts(self, rec, trees=True):
        return self.parts

    boxes = aparts      # (Models.boxes: building_of and building_area read the boxes of the parts)


def two_touching_buildings(map_a, map_b):
    """A house (x 0..6) and a Center (x 6..12) whose walls touch at x 6: each with its own door part."""
    parts = [part('da', 2.5, 3.5, 4, 5, 'door'), part('wa', 0, 6, 0, 4), part('ra', 0, 6, 0, 3),
             part('db', 8.5, 9.5, 4, 5, 'door'), part('wb', 6, 12, 0, 4), part('rb', 6, 12, 0, 3)]
    da = door('com_doorway', 3.0, 4.5, ['da'])
    db = door('doorway_01_pc', 9.0, 4.5, ['db'])
    rec = dict(name='t', doors=[da, db])
    f._BUILDINGS.clear()
    f._DOOR_MAPS.clear()
    f._DOOR_MAPS[f.door_key(rec, da)] = map_a
    f._DOOR_MAPS[f.door_key(rec, db)] = map_b
    return Models(parts), rec, da, db


def test_touching_buildings_with_doors_to_different_places_are_two_buildings():
    models, rec, da, db = two_touching_buildings('cerulean_house3', 'cerulean_center')
    a = f.building_of(models, rec, da)
    b = f.building_of(models, rec, db)
    assert a == {'da', 'wa', 'ra'} and b == {'db', 'wb', 'rb'}, (a, b)
    assert not a & b


def test_doors_into_the_same_place_stay_one_building():
    models, rec, da, db = two_touching_buildings('pewter_museum', 'pewter_museum')
    a = f.building_of(models, rec, da)
    assert a == {'da', 'wa', 'ra', 'db', 'wb', 'rb'}, a


def test_no_house_is_drawn_with_a_mart_or_center_model():
    """Viridian's model calls every door town002_00_doorway (so 'house'): Bill's Sea Cottage took its Mart (the smallest 'house'). The walls
    say what a door is, and the census (mislabelled) over every placed building is empty."""
    def wall(key, x0, x1, material):
        p = part(key, x0, x1, 0, 4)
        p['tris'] = [(material, None)]
        return p
    def named(node, cx, parts):
        d = door(node, cx, 4.5, parts)
        d['bbox'] = (cx - 0.5, cx + 0.5, 4.1, 4.9)
        return d
    parts = [wall('h', 0, 6, 'house03_01_area02'), wall('m', 10, 16, 'bldg_shop_wall01_com'), wall('c', 20, 26, 'bldg_pc_wall01_com'),
             wall('g', 30, 36, 'bldg_gym_wall01_com')]
    doors = [named('town002_00_doorway', 3.0, ['h']), named('town002_00_doorway', 13.0, ['m']), named('town002_00_doorway', 23.0, ['c']),
             named('town002_00_doorway', 33.0, ['g']), named('doorway_01_minka01', 3.0, []), named('doorway_01_shop', 13.0, [])]
    got = [f.wall_kind(d, parts) for d in doors]
    assert got == ['house', 'shop', 'pc', 'gym', 'house', 'shop'], got
    placed = [dict(kind='house', wall='house'), dict(kind='shop', wall='shop'), dict(kind='pc', wall='pc'), dict(kind='gym', wall='gym'), dict(kind='house')]
    assert f.mislabelled(placed) == []
    assert len(f.mislabelled([dict(kind='house', wall='shop'), dict(kind='house', wall='pc'), dict(kind='shop', wall='house')])) == 3
    # A real run's census (Setup's own output), when one is named: the list is empty.
    out = os.environ.get('FR3D_LETSGO_OUT')
    if out and os.path.exists(os.path.join(out, 'scenery.json')):
        import json
        manifest = json.load(open(os.path.join(out, 'scenery.json'), encoding='utf-8'))
        every = [dict(b, map=m) for m, e in manifest.items() for b in e.get('fit', {}).get('buildings', [])]
        assert f.mislabelled(every) == [], f.mislabelled(every)


def test_only_the_parts_over_a_walked_on_cell_are_taken_off_a_building():
    """Bill's Sea Cottage: its steps and porch stand over the path cells and are cut off the building; its walls, which cover none, stay."""
    seen = []
    class Rules:
        def placed_cells(self, parts, src, dst, k, ground, fm, free, low=None):
            seen.append([p['key'] for p in parts])
            return ([(51, 5)] if parts[0]['key'] in ('porch', 'steps') else []), 0.
    def mine(key, x0, x1, z0, z1, material, kind='building'):
        return dict(part(key, x0, x1, z0, z1, kind), tris=[(material, [(x0, 0, z0)])])
    parts = [mine('wall', 49, 53, 1.7, 4.85, 'house03'), mine('porch', 50, 53, 4.6, 5.75, 'house04'), mine('rail', 50, 53, 4.6, 4.7, 'house04'),
             mine('steps', 50.5, 51.5, 5.75, 6.4, 'house04'), mine('door', 50.5, 51.5, 3.65, 4.6, 'doorway', 'door')]
    d = door('doorway_01', 51.0, 4.1, ['door'])
    d['bbox'] = (50.5, 51.5, 3.65, 4.6)
    d['opening'] = 'down'
    Rules.placed_cells = lambda self, parts, *a, **k: ([(51, 5)] if parts[0]['key'] in ('porch', 'steps') else [], 0.)
    real, f.area_rules = f.area_rules, Rules()
    try:
        got = f.porch_off(parts, {'wall', 'porch', 'rail', 'steps', 'door'}, None, None, 1.0, None, None, [], d)
    finally:
        f.area_rules = real
    assert got == {'wall', 'door'}, got   # the rail covers no cell alone but is the porch's own material


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)


def test_a_gates_door_is_never_paired_with_the_undergrounds_hut():
    """#11 (G25): Route 5's drawn gate stood on the Underground Path's hut entry (nearest) and again, as a stand-in, on the Saffron gate: one
    building twice. A hut entry is no gatehouse: the gate's door is left for the gate entry, and the hut takes a house."""
    import world_fit as w
    import scenery_kinds as sk
    assert sk.door_kind('underground_path_north_entrance') == 'hut' and sk.door_kind('route5_gate_south') == 'gate'
    gate = dict(centre=(31.0, 30.0), kind='gate')
    kinds = ['hut', 'gate']
    tiles = [(31.0, 31.0), (24.5, 32.0)]
    pairs = w._match([gate['centre']], tiles, 3.0, ok=lambda i, j: not (kinds[j] == 'hut' and gate.get('kind') == 'gate'))
    assert pairs == {}, pairs
    assert w._match([gate['centre']], tiles, 3.0) == {0: 0}, 'without the rule the gate takes the hut'
