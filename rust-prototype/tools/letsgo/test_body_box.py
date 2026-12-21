"""props-left (1.3.1): a prop that reaches into the space RED's body takes (the middle half of a cell, 0.25 to 1.6 above the ground) over a cell FireRed walks is moved or
taken away whatever its sample count (rule P named a cell only at 8 of its 16 samples: a lamp post or a rail was never named). One that stays outside the box
(a low plant under 0.25, a thing above 1.6, or at the cell's edge) is left alone. Made-up maps, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_over_walked import FLAT, box  # noqa: E402

FM = dict(tiles=['.....', 'XXXXX', '.....'])


def test_a_thin_rail_reaching_into_the_middle_of_a_walked_cell_is_moved_out_of_the_box():
    post = box((0, 0), 1.9, 2.1, 0.2, 1.8, y1=0.8, name='lamp01')       # a thin rail, its middle on the blocked row, its end 0.2 into the walked cell's middle: a few samples, never 8
    assert area_rules.over_walked([post], FM, FLAT) == {}, 'rule P never named it'
    res = area_rules.over_walked_props([post], FM, FLAT)
    assert (0, 0) in res['moved'] and not res['gone'], res
    moved = area_rules.moved_part(post, res['moved'][(0, 0)])
    assert area_rules.body_box_cells([t for _, t in moved['tris']], FLAT, 0.0, FM) == set()


def test_a_post_at_the_cells_edge_or_low_or_high_is_left_alone():
    edge = box((0, 0), 2.35, 2.45, 0.3, 1.7, y1=0.8)                      # its end 0.3 from the walked cell's middle: outside the half
    low = box((1, 0), 3.9, 4.1, 0.2, 1.8, y1=0.2)                          # 0.2 high: under 0.25
    high = box((2, 0), 0.9, 1.1, 0.2, 1.8, y0=1.7, y1=2.5)                 # starts at 1.7: over 1.6
    res = area_rules.over_walked_props([edge, low, high], FM, FLAT)
    assert res['moved'] == {} and not res['gone'] and not res['cut'], res
