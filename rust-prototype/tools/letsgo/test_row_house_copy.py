"""Saffron's Copycat house (22, 14): an entry no building of its map belongs to takes a copy of the map's own nearest row house, not another town's. Made-up data.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_row_house_copy.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as field  # noqa: E402
import world_fit  # noqa: E402


def entry(x, z, kind='house'):
    return dict(at=[x, z], kind=kind)


def door(node):
    return ('model', dict(node=node))


ROW = world_fit.MADE_FRONT + 'row:6'
ENTRIES = [entry(22, 14), entry(27, 21), entry(43, 38), entry(8, 27, 'gate'), entry(40, 12)]
DOORS = {(27, 21): door(ROW), (43, 38): door(world_fit.MADE_FRONT + 'row:1'), (8, 27): door(ROW), (40, 12): door('town011_door03')}


def test_the_nearest_row_house_of_the_map_is_copied():
    assert field.row_house_copy(entry(22, 14), ENTRIES, DOORS) == DOORS[(27, 21)]


def test_a_door_of_the_models_own_and_a_gate_are_no_row_house():
    assert field.row_house_copy(entry(22, 14), ENTRIES, {(40, 12): DOORS[(40, 12)], (8, 27): DOORS[(8, 27)]}) is None


def test_only_a_house_takes_a_row_house():
    assert field.row_house_copy(entry(22, 14, 'gate'), ENTRIES, DOORS) is None


def test_the_importer_places_the_copy_as_a_second_copy_and_counts_it_as_the_maps_own():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'row_house_copy(e, all_entries, own_tiles)' in src and 'second = row_copy = second_copy_at(e, src)' in src


def test_the_step_on_a_made_up_map_stands_the_copy_at_the_house_with_no_building():
    # to the end of the step: pick the row house, then place it from that door at the entry that has none, as place_entry does (second_copy)
    from test_gate_slide import ROWS, made_map, solid, box_building
    fm = made_map(ROWS)
    front = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node=ROW, parts=[(1, 0)], kind='house')
    rec = dict(doors=[front], name='town')
    parts = [box_building(0.0, 8.0, 1.0, 4.5), solid((3, 0), 0.0, 8.0, 1.0, 6.5, 2.8, y0=2.8)]

    class Models:
        def aparts(self, r, trees=True):
            return parts
        boxes = aparts

        def lighten(self, r):
            pass
    bare = dict(at=(3.5, 4.0), kind='house', map='m', cells=[(3, 4), (4, 4)])
    src = field.row_house_copy(bare, [bare, entry(27, 21)], {(27, 21): (rec, front)})
    placed = field.second_copy(Models(), [(src[0], src[1], 'own')], bare, fm, lambda x, z: 0.0, pinned=True)
    assert placed is not None and placed['rec'] is rec and placed['door'] is front and placed['cells'] == [], placed
