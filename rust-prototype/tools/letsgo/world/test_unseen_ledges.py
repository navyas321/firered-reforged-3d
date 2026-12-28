"""The unseen test's reading of a ledge out of doors (D-2036, D-2038): the maker lays no rock on a ledge, so what shows the step is
forgiven: a drop on the diagonal, the foot of a higher walk, a slope's low end."""
import json

import numpy as np

from world import unseen


def floor(y):
    return ('g', y)


SHUT, WALKED = [(1, 0)], {(0, 0), (2, 1)}


def test_a_drop_or_a_higher_walk_on_the_diagonal_shows_a_ledge():
    for other in (0.5, 1.5):
        tops = {(0, 0): floor(1.0), (1, 0): floor(1.0), (2, 1): floor(other)}
        assert unseen.alike(SHUT, WALKED, tops) == SHUT, 'a room has no ledge'
        assert unseen.alike(SHUT, WALKED, tops, ledge=True) == []
    assert unseen.alike(SHUT, WALKED, {(0, 0): floor(1.0), (1, 0): floor(1.0), (2, 1): floor(1.1)}, ledge=True) == SHUT, 'level is level'


def test_a_slope_is_read_at_its_low_end():
    tops = {(0, 0): floor(1.0), (1, 0): floor(1.0), (2, 1): floor(0.85)}
    assert unseen.alike(SHUT, WALKED, tops, ledge=True) == SHUT
    assert unseen.alike(SHUT, WALKED, tops, ledge=True, low={(2, 1): 0.69}) == []


def test_the_made_place_s_stairs_give_their_low_end(tmp_path):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps({'zone': 'z', 'cells': {}}))
    flat = lambda x0, z0, y0, y1: np.array([[(x0, y0, z0), (x0 + 1, y0, z0), (x0, y1, z0 + 1)], [(x0 + 1, y0, z0), (x0 + 1, y1, z0 + 1), (x0, y1, z0 + 1)]], float)
    # walk (0,0) and shut (1,0) level at 1; the flight (2,1) falls from 1.0 to 0.6 toward the south
    drawn = [('g', np.concatenate([flat(0, 0, 1, 1), flat(1, 0, 1, 1), flat(2, 1, 1.0, 0.6)]))]
    zone = dict(cells=['.#.', '##.'], doors=[], floor=['ggg', 'ggx'], floor_kinds={'g': 'grass', 'x': 'stairs'})
    read = unseen.parts
    unseen.parts = lambda path: drawn
    try:
        (tmp_path / 'p.glb').write_bytes(b'')
        rows = [{'model': 'p.glb', 'at': [0, 0, 0]}]
        assert (1, 0) in unseen.cells(str(tmp_path), 'z', zone, rows, [], own=False)
        assert (1, 0) not in unseen.cells(str(tmp_path), 'z', zone, rows, [], own=False, ledge=True)
    finally:
        unseen.parts = read
