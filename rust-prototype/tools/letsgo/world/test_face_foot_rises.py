"""A shut rock cell at the foot of a higher face, level with a walk beside it, is FireRed's cliff face on that cell: left flat it
read as ground one can walk on (201 of the unseen cells of the three largest places, 12-28)."""
import made_ground

# a marked top, two rows of face under it, the walk
ZONE = dict(kind='route', cells=['###', '###', '###', '...'], walls=['rrr', 'rrr', 'rrr', '   '], tops=['TTT', '   ', '   ', '   '],
            floor=['   '] * 3 + ['sss'], floor_kinds={'s': 'sand'}, heights=[[331] * 3] * 4)


def test_the_face_s_foot_beside_a_level_walk_rises_with_the_face_behind_it():
    tops, faces = made_ground.rock_field(dict(ZONE))
    assert faces[1, 2][0] == faces[1, 1][0] > 3.31 + 0.5


def test_a_boulder_at_the_face_s_foot_stays_low():
    tops, faces = made_ground.rock_field(dict(ZONE, boulders=[[1, 2, 1, 1]]))
    assert (1, 2) not in faces and (1, 2) not in tops


def test_a_cell_firered_draws_as_sand_beside_a_boulder_is_not_raised():
    zone = dict(ZONE, floor=['   ', '   ', 'ss ', 'sss'], boulders=[[0, 2, 1, 1]])
    tops, faces = made_ground.rock_field(zone)
    assert faces.get((1, 2), (3.31,))[0] < 3.31 + 0.5
