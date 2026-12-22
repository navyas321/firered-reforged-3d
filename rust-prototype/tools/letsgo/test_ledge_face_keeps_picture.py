"""route4-ledge-again (BUG-2da18907): 1.3.1's route4-wedge-9-10 still showed row z = 7 (x 3 to 7, jumped south) as a tan slab with a lip and no drop. The made files (route4_3.glb)
hold the drop there as soil08_com and grass01_com triangles, steep (normal y 0.28, z 0.96) at z 7.65 to 7.8: the half of the face over the landing cells (row 8, which one walks on),
re-skinned to the ground's picture by the S-16 rule (`flat`), which spares a ledge's face only on a `north` map. Route 4 is not one. The rule spares every map's ledge faces."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as field  # noqa: E402


def _route4_like():
    tiles = ['.' * 6, '.' * 6, 'LLLLL' + '.', '.' * 6]       # a ledge row on z = 2 jumped south (behaviour 0x3b), the landing row below it
    behaviors = [0] * 24
    for x in range(5):
        behaviors[2 * 6 + x] = 0x3b
    return dict(id='route4', tiles=tiles, behaviors=behaviors, cells=[0] * 24, connections=[], warps=[], props=[])


def test_a_map_without_the_north_flag_keeps_its_ledge_faces_too():
    assert not field.MAPS.get('route4', {}).get('north'), "Route 4 is not a `north` map: that is the fault"
    cells = field.ledge_jump_cells(_route4_like())
    assert sorted((x, z) for x, z, _ in cells) == [(x, 2) for x in range(5)]


def test_the_half_of_a_face_over_the_landing_row_is_inside_the_jump_zone():
    cells = field.ledge_jump_cells(_route4_like())
    # a steep triangle's middle at z = 2.7 (route4: 7.7): along the jump 0.7, over the landing cell (row 3), across within the cell
    assert field.in_ledge_jump(cells, 2.0, 2.7)
    assert not field.in_ledge_jump(cells, 2.0, 3.6), "a piece a whole cell past the jump is no face of it"
