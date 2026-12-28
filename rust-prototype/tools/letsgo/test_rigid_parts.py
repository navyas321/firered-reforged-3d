"""An effect model's mesh without weights goes with its own bone where a clip moves it (SHARPEN's folding cube). Made-up bones."""
import numpy as np

import char2glb

BONES = [{'name': 'Origin', 'parent': -1}, {'name': 'locator', 'parent': 0}, {'name': 'piece', 'parent': 1},
         {'name': 'still', 'parent': -1}]


def clips(*names):
    return {'Play': ({'bones': {n: {'trans': [], 'rot': [], 'scale': []} for n in names}},)}


def test_a_bone_a_clip_moves_and_the_bones_under_it_carry_their_meshes():
    assert char2glb.moved_bones(BONES, clips('locator')) == {1, 2}
    assert char2glb.moved_bones(BONES, clips('piece')) == {2}
    assert char2glb.moved_bones(BONES, {}) == set()


def test_a_mesh_without_weights_on_a_moved_bone_is_skinned_wholly_to_it():
    joints, weights = char2glb.ridden(3, 2)
    assert joints == [(2, 0, 0, 0)] * 3 and weights == [(1.0, 0.0, 0.0, 0.0)] * 3


def test_the_points_of_a_ridden_mesh_go_where_the_clip_takes_its_bone():
    bones = [{'name': 'piece', 'parent': -1}]
    bind = [((0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0))]
    ibm = [np.eye(4)]
    anim = {'bones': {'piece': {'trans': [(0, (0.0, 0.0, 0.0)), (10, (0.0, 50.0, 0.0))], 'rot': [], 'scale': []}}}
    joints, weights = char2glb.ridden(1, 0)
    cols = {11: joints, 12: weights}
    got = char2glb.posed([(1.0, 2.0, 3.0)], cols, bones, bind, ibm, [0], anim, 10)
    assert np.allclose(got, [[1.0, 52.0, 3.0]])


def bone(turn, at=(0.0, 0.0, 0.0)):
    bind = [(at, turn, (1.0, 1.0, 1.0))]
    return [{'name': 'piece', 'parent': -1}], bind


def drawn(points, turn, at=(0.0, 0.0, 0.0), end=None):
    """Where the game draws a weightless mesh's points: written by the converter, then skinned to its bone through the clip."""
    bones, bind = bone(turn, at)
    rest = char2glb.world_matrices(bones, bind)[0]
    written, _ = char2glb.in_bone_space(points, [(1.0, 0.0, 0.0)] * len(points), rest)
    joints, weights = char2glb.ridden(len(points), 0)
    keys = {'trans': [(0, at), (10, end or at)], 'rot': [], 'scale': []}
    return char2glb.posed(written, {11: joints, 12: weights}, bones, bind, [np.linalg.inv(rest)], [0], {'bones': {'piece': keys}}, 10)


QUARTER_Y = (0.0, 2 ** -0.5, 0.0, 2 ** -0.5)
HALF_Y = (0.0, 1.0, 0.0, 0.0)


def test_a_weightless_mesh_on_a_turned_bone_stands_in_the_bones_space():
    assert np.allclose(drawn([(1.0, 0.0, 0.0)], QUARTER_Y), [[0.0, 0.0, -1.0]])


def test_equal_meshes_on_bones_turned_apart_do_not_lie_on_each_other():
    points = [(1.0, 0.0, 1.0), (2.0, 0.0, 2.0)]
    assert not np.allclose(drawn(points, (0.0, 0.0, 0.0, 1.0)), drawn(points, HALF_Y))


def test_a_piece_moved_ten_ends_inside_its_cube():
    # SHARPEN's numbers, made up: an eighth of a ball, -10 to 0, on a turned bone that the clip moves to (10, 10, 10).
    got = np.array(drawn([(-10.0, -10.0, -10.0), (0.0, 0.0, 0.0)], HALF_Y, end=(10.0, 10.0, 10.0)))
    assert (np.abs(got - 10.0) <= 10.0 + 1e-6).all(), got
