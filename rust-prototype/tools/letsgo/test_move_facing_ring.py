"""PSYCHIC's rings at the foe: a flat ring that faces the eye takes no chance turn that would tip it edge on."""
from moves import lg_particles
from test_move_particles import block

FULL = [6.2832, 1.0]
FLAT = [[-1, -1, 0], [1, -1, 0], [0, 1, 0]]


def turned(mesh, turn3, stand=1):
    return lg_particles.faces_eye({'mesh': {'pos': mesh}, 'turn3': [list(a) for a in turn3]}, block(bytes_=[(0x8aa, stand)]))['turn3']


def test_a_flat_ring_that_faces_the_eye_is_not_tipped_by_chance():
    assert turned(FLAT, [FULL, FULL, FULL])[:2] == [[0.0, 0.0], [0.0, 0.0]]
    assert turned(FLAT, [FULL, FULL, FULL])[2] == FULL          # it still turns in the eye's own plane


def test_a_fixed_turn_a_solid_mesh_and_a_mesh_in_the_world_keep_theirs():
    fixed = [[0.8727, 0.0], [0.0, 0.0], FULL]
    assert turned(FLAT, fixed) == fixed
    solid = FLAT + [[0, 0, 1]]
    assert turned(solid, [FULL, FULL, FULL]) == [FULL, FULL, FULL]
    assert turned(FLAT, [FULL, FULL, FULL], stand=3) == [FULL, FULL, FULL]
