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
