"""Pattern Bush's and Berry Forest's ways out are sand on FireRed's maps and path in the zone's floor, but their kind of made ground named
no path material: the sand was drawn as lawn (BUG-5e1a7bc4)."""
import json
import os

with open(os.path.join(os.path.dirname(__file__), 'dress.json'), encoding='utf-8') as f:
    DRESS = json.load(f)


def test_the_kind_a_wood_wears_names_a_path():
    for place in ('pattern_bush', 'berry_forest'):
        assert DRESS['kinds'][DRESS['places'][place]].get('path'), place


def test_the_safari_names_a_path_for_its_lanes():
    assert DRESS['kinds']['safari'].get('path')
