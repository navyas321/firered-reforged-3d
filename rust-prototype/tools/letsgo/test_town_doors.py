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

    def aparts(self, rec):
        return self.parts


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


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)
