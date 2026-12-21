"""vp-cobble-blocks (D-1278): Route 2's south gate house (FireRed (5.5, 51), `route2_gate_south`) was not drawn, and FireRed's kit body and the blue door
drew in its place with plain cobble cubes under it.

The 1.2.1 import's log for Route 2 (reports/celadon-backdoor/census4/new-route2.log): the entry's own gate, paired by its door
(road002_1_gate01_area02_00, door (5.39, 46.12): 4.9 tiles from the entry, inside SF-4b's PAIR_REACH of 8), keeps 2 cells one walks on under its walls
at its best scale 0.8; no stand-in fits ("4 stand-in door(s) opening away from its way out"), so `place_building` returned None and the entry was
listed in `no_building`. For an entry's own building that fits at no scale, `place_building` kept the best fit only for a landmark or in the pinned
(maps batch 1) rule (D-617: no entry is ever "not drawn"); every other map lost the building.

A Let's Go building whose door sits off FireRed's entry is still placed at FireRed's entry, at its best fit with the cells it covers listed
(the cells go to the map's own record of what stands on a cell one walks on, as the pinned rule has it)."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import world_fit  # noqa: E402
from test_area_rules import made_map  # noqa: E402
from test_one_building_per_building import Models, walls  # noqa: E402


def route2_like():
    """FireRed's Route 2 gate row: a blocked body (rows 0..2), the two door cells of the entry at (4, 3) and (5, 3), the road south of it."""
    fm = made_map(['XXXXXXXXXXXX', 'XXXXXXXXXXXX', 'XXXXXXXXXXXX', 'XXXX..XXXXXX', '............', '............', '............', '............'])
    return fm, dict(at=(5.0, 3.0), cells=[(4, 3), (5, 3)], kind='gate', map='route2_gate_south')


def gate_with_apron():
    """A gate whose own door part carries two low slabs, one each side of the door, that reach onto the road: at every scale they cover the road
    cells beside the cell in front of the entry, never the way out itself, and the door's own parts are never taken off (`porch_off`)."""
    wall = dict(key=(1, 0), kind='building', tris=walls(1.6, 6.4, 0.6, 3.5), bbox=(1.6, 6.4, 0.6, 3.5))
    def quad(x0, x1):
        return [('bm_step', t) for t in (((x0, 0.5, 3.5), (x1, 0.5, 3.5), (x1, 0.5, 4.5)), ((x0, 0.5, 3.5), (x1, 0.5, 4.5), (x0, 0.5, 4.5)))]
    door_part = dict(key=(1, 1), kind='door', tris=quad(1.8, 2.6) + quad(5.4, 6.2), bbox=(1.8, 6.2, 3.5, 4.5))
    bbox = (3.6, 4.4, 3.3, 3.5)
    door = dict(opening='down', bbox=bbox, centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2), node='gate01_door', parts=[(1, 1)], kind='gate')
    return dict(doors=[door], name='road002_1_gate01_area02_00', aparts=[wall, door_part]), door


def test_an_own_building_whose_best_fit_keeps_two_cells_is_placed_at_the_entry_not_dropped():
    fm, entry = route2_like()
    rec, door = gate_with_apron()
    strict = area_rules.STRICT_PLACED
    area_rules.STRICT_PLACED = False
    imp.reset_map_state()
    lines = []
    # This test is about the fall-back where NO slide mends the building (a gate whose walls stand on the way out now slides back first, GATE-SLIDE-1221):
    # the slide is switched off here so the path under test is the one reached; the slide itself is tested in test_gate_slide.py.
    slide = imp.SLIDE_MAX
    imp.SLIDE_MAX = 0.0
    try:
        got = imp.place_building(Models(), [(rec, door, 'own')], entry, fm, lambda x, z: 0.0, log=lines.append)
    finally:
        imp.SLIDE_MAX = slide
        area_rules.STRICT_PLACED = strict
        imp.reset_map_state()
    assert any('keeps 2 cell(s) one walks on under its walls' in ln for ln in lines), lines
    assert got is not None, 'route2_gate_south: the own building that keeps cells at its best fit is dropped, the entry goes to no_building'
    assert got['rec'] is rec and got['door'] is door
    assert len(got['cells']) == 2 and all(z == 4 for _, z in got['cells']) and not set(got['cells']) & set(imp.exit_cells(fm, entry))
    assert got['dst'] == world_fit.entry_face(entry, 'down')      # placed at FireRed's entry, wherever its door was in Let's Go's
