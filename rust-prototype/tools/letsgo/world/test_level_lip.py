"""A ledge's lip is a length whose two ends are alike: cell beside cell it reads as one ledge (BUG-5e1a7c73). SIX ISLAND's stood as four loose
blocks, the cut taken being the fullest one, whose top climbs within its cell."""
import struct

from world import made_edges


def model(*quads):
    """One mesh of `quads` (four corners each, in cells), facing south."""
    corners = [p for a, b, c, d in quads for p in (a, b, c, a, c, d)]
    data = b''.join(struct.pack('<3f', *p) for p in corners)
    mesh = dict(polys=[dict(material=0, faces=list(range(len(corners))))], attrs=[dict(type=0, fmt=0, count=3)], data=data)
    return dict(materials=[dict(name='cliff01')], meshes=[mesh], groups=[dict(bone=0, mesh=0)])


def face(x0, x1, west, east, z=5.0):
    return (x0, 0, z), (x1, 0, z), (x1, east, z), (x0, west, z)


def placed(bone, point, direction=False):
    return list(point)


def test_the_length_whose_ends_are_alike_is_taken_before_a_fuller_one_that_climbs():
    climbing = [face(2, 2.5, 0.5, 0.75), face(2.5, 3, 0.75, 1.0), face(2, 2.5, 0.25, 0.25), face(2.5, 3, 0.25, 0.25)]      # the fullest
    flat = [face(6, 6.5, 0.5, 0.5), face(6.5, 7, 0.5, 0.5)]
    cut, (middle, low, _) = made_edges.even(model(*climbing, *flat), placed, 'cliff01', 1)
    assert (middle, low, cut['height']) == (6.5, 0, 0.5)


def test_where_no_length_has_like_ends_the_fullest_still_stands():
    only = [face(2, 2.5, 0.5, 0.75), face(2.5, 3, 0.75, 1.0)]
    assert made_edges.even(model(*only), placed, 'cliff01', 1)[1][0] == 2.5
