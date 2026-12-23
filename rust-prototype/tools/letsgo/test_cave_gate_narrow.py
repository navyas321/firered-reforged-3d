"""D-1460: a cave gate wider than its block stands with a side face on the walked cell either side of it (Tanoby Ruins, eight cells).
Sliding cannot mend that (one side only moves onto the other), so the gate is narrowed about its way in. Made-up maps, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_cave_gate_narrow.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import world_fit  # noqa: E402
from test_over_walked import FLAT, box_tris, part_of  # noqa: E402

DOOR = (4.0, 1.0)      # the door cell; the cells 3..5 of its row are the gate's block, 2 and 6 are walked
FM = dict(tiles=[list('.........'), list('...XXX...'), list('.........')])


def gate(half):
    """Two posts, their outer side faces `half` cells either side of the way in."""
    return [part_of('left', box_tris(DOOR[0] - half, DOOR[0] - 0.6, 0.7, 1.2, 0.0, 1.5, 'cavegate01'), 'building'),
            part_of('right', box_tris(DOOR[0] + 0.6, DOOR[0] + half, 0.7, 1.2, 0.0, 1.5, 'cavegate01'), 'building')]


def named(parts, k):
    fit = dict(cx=DOOR[0], cz=DOOR[1], kx=k, kz=1.0, dx=0.0, dz=0.0)
    return area_rules.over_walked([area_rules.moved_part(p, fit) for p in parts], FM, FLAT, set(), least=world_fit.SUB)


def test_a_gate_too_wide_is_narrowed_until_no_side_face_stands_on_a_walked_cell():
    parts = gate(1.762)
    assert {c for c in named(parts, 1.0)} == {(2, 1), (6, 1)}, named(parts, 1.0)
    k = area_rules.narrowed_gate(parts, FM, FLAT, set(), (0, 1), DOOR)
    assert k is not None and 0.8 <= k < 1.0 and not named(parts, k), k


def test_a_gate_that_keeps_to_its_block_is_left_as_it_is():
    assert area_rules.narrowed_gate(gate(1.45), FM, FLAT, set(), (0, 1), DOOR) is None
