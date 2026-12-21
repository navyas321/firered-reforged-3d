"""A made object cut from another made object has a name (a Mart's wall case, 12-21). `Model.name(i)` of an object read `bones[objects[i][0]]`, so an object whose
base is itself an object (K3's front slice of a lump group: `front_slice` stores the group's id as the slice's bone) raised IndexError and stopped the rooms
importer at VermilionCity_Mart. The name of an object cut from an object is the base object's name, then its own. Made-up model, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402


def model():
    m = object.__new__(R.Model)
    m.m = {"bones": [{"name": "root", "parent": -1}, {"name": "shelf", "parent": 0}]}
    m.objects = {}
    return m


def test_a_lump_group_is_named_after_its_bone():
    m = model()
    m.objects[2] = (1, [], "lumps0")
    assert m.name(2) == "shelf#lumps0"


def test_a_front_slice_of_a_lump_group_is_named_after_the_group():
    m = model()
    m.objects[2] = (1, [], "lumps0")
    m.objects[3] = (2, [], "front")
    assert m.name(3) == "shelf#lumps0#front"
