"""harbour-buildings (1.3.2): the ferry harbour one walks into on the Sevii islands was "not drawn": every town house, at the scales a building takes, stood over a
cell one walks on round its door. A house of the map now takes the box of FireRed's own harbour cells, its door at the entry. Made maps and parts, no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules
import import_letsgo_field as imp
from test_area_rules import made_map
from test_gate_slide import solid

# the harbour's cells are (3..5, 1..3); the door cell (4, 3); everything else is walked on
ROWS = ['.........', '...XXX...', '...XXX...', '...XXX...', '.........', '.........']
CELLS = [(x, z) for x in (3, 4, 5) for z in (1, 2, 3)]


def models_of():
    door = dict(opening='down', bbox=(7.5, 8.5, 11.875, 12.0), centre=(8.0, 11.9375), node='door', parts=[(1, 0)], kind='house')
    rec = dict(doors=[door], name='town')
    parts = [solid((1, 0), 0.0, 16.0, 0.0, 12.0, 2.0)]      # a town house far wider and deeper than the harbour's three cells

    class Models:
        def aparts(self, r, trees=True):
            return parts
        boxes = aparts

        def lighten(self, r):
            pass
    return Models(), [(rec, door, 'house')], parts


def test_the_harbour_takes_a_house_of_the_map_in_the_box_of_its_own_cells_with_the_door_at_the_entry():
    models, cands, parts = models_of()
    fm = made_map(ROWS)
    entry = dict(at=(4, 3), kind='house', map='m', cells=CELLS)
    assert imp.place_building(models, cands, entry, fm, lambda x, z: 0.0, log=lambda *a: None) is None, 'at a building scale it fits nowhere: today it is not drawn'
    pl = imp.harbour_copy(models, cands, entry, fm, lambda x, z: 0.0)
    assert pl is not None and pl['cells'] == []
    kx, kz = pl['axis']
    cover = set(area_rules.covered_cells(parts, pl['src'], pl['dst'], pl['scale'], lambda x, z: 0.0, kx=kx, kz=kz, tall=True, fm=fm))
    assert cover and cover <= set(CELLS), cover
    assert pl['dst'] == __import__('world_fit').entry_face(entry, 'down'), 'the door stands at the entry'


def test_only_a_door_into_a_harbour_room_is_a_harbour_entry():
    fm = dict(warps=[dict(at=[4, 3], map='two_island_harbor'), dict(at=[1, 1], map='two_island_house')])
    assert imp.harbour_entry(fm, dict(at=(4, 3)))
    assert not imp.harbour_entry(fm, dict(at=(1, 1)))


def test_place_entry_gives_a_harbour_its_building_before_it_is_listed_as_not_drawn():
    src = open(imp.__file__, encoding='utf-8').read()
    at = src.index('harbour_copy(models, cands, e, fm, ground_final)')
    assert at < src.index('of its kind in the models read: not drawn')
