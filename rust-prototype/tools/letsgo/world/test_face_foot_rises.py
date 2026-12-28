"""A shut rock cell at the foot of a higher face, level with a walk beside it, is FireRed's cliff face on that cell: left flat it
read as ground one can walk on (201 of the unseen cells of the three largest places, 12-28)."""
import made_ground
from layers import wall_kinds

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


# a lawn, as FireRed lays it at most of its cliffs' feet: with a marked top behind two rows of face, and with a higher walk behind one
LAWN = dict(ZONE, floor=['   '] * 3 + ['ggg'], floor_kinds={'g': 'grass'})
BETWEEN = dict(kind='route', cells=['...', '###', '###', '###', '...'], walls=['   ', 'rrr', 'rrr', 'rrr', '   '], tops=['   '] * 5,
               floor=['ggg', '   ', '   ', '   ', 'ggg'], floor_kinds={'g': 'grass'}, heights=[[431] * 3] + [[331] * 3] * 4)


def test_a_cliff_s_foot_beside_a_lawn_rises_and_wears_rock():
    tops, faces = made_ground.rock_field(dict(LAWN))
    assert faces[1, 2] == (faces[1, 1][0], 'rock') and faces[1, 2][0] > 3.31 + 0.5


def test_a_foot_with_one_row_of_higher_rock_behind_rises_too():
    tops, faces = made_ground.rock_field(dict(BETWEEN))
    assert faces[1, 3] == (faces[1, 2][0], 'rock') and faces[1, 3][0] > 3.31 + 0.5


def test_a_stone_post_beside_a_door_at_a_cliff_s_foot_is_not_raised():
    """Ruin Valley's Dotted Hole (23,24), (25,24): FireRed draws a stone post on each side of the door: a thing, not rock's to raise."""
    for tile in (0x32E, 0x367):
        place = dict(tilesets=['primary/general', 'secondary/sevii_islands_67'], cells=[0x70] * 7 + [tile, 0x70] + [0] * 3)
        walls, boulders = wall_kinds.bouldered(place, ZONE['cells'], ZONE['walls'])
        assert walls[2] == 'rwr' and boulders == []
        _, faces = made_ground.rock_field(dict(ZONE, walls=walls, floor=['   '] * 3 + ['ggg'], floor_kinds={'g': 'grass'}))
        assert faces.get((1, 2), (3.31,))[0] < 3.31 + 0.5, tile


def test_a_sand_foot_with_one_row_of_higher_rock_behind_rises_too():
    """FireRed draws cliff there as well (10 of 10 sampled; Navel Rock (12,6), (12,7))."""
    tops, faces = made_ground.rock_field(dict(BETWEEN, floor=['sss', '   ', '   ', '   ', 'sss'], floor_kinds={'s': 'sand'}))
    assert faces[1, 3] == (faces[1, 2][0], 'rock') and faces[1, 3][0] > 3.31 + 0.5


def test_a_foot_cell_that_holds_a_thing_or_a_way_is_not_raised():
    for held in (dict(spots=[dict(cell=[1, 2])]), dict(doors=[dict(cells=[[1, 2]])]),
                 dict(floor=['   ', '   ', ' x ', 'sss'], floor_kinds={'s': 'sand', 'x': 'stairs'})):
        _, faces = made_ground.rock_field(dict(ZONE, **held))
        assert faces.get((1, 2), (3.31,))[0] < 3.81, held


def test_two_rock_cells_between_a_high_and_a_low_walk_are_both_the_cliff():
    """Ruin Valley (35..36, 11..17): FireRed draws the cliff's side tile on both columns, so its foot stands on the low walk's line."""
    for letter, kind in (('g', 'grass'), ('s', 'sand')):
        zone = dict(kind='route', cells=['.##.'] * 3, walls=[' rr '] * 3, floor=['%s  %s' % (letter, letter)] * 3, floor_kinds={letter: kind},
                    heights=[[181, 181, 81, 81]] * 3)
        _, faces = made_ground.rock_field(dict(zone))
        assert faces[1, 1][0] == 1.81 and faces[2, 1] == (1.81, 'rock'), faces
        sides = made_ground.sides(zone, {'r': 1.0})
        assert any(s['line'] == 3.0 and s['turn'] in (90, 270) and s['rock'] and s['lean'] >= 0.2 for s in sides)
        assert not any(s['line'] == 2.0 and s['turn'] in (90, 270) for s in sides)


def test_a_foot_two_cells_deep_rises_with_the_rock_behind_it():
    """Mt. Ember (19,16) in small: a low walk west and north, a high walk east."""
    heights = [[31] * 5] + [[31, 31, 31, 31, 181] for _ in range(3)]
    zone = dict(kind='route', cells=['.....', '.###.', '.###.', '.###.'], walls=['     ', ' rrr ', ' rrr ', ' rrr '],
                floor=['ggggg', 'g   g', 'g   g', 'g   g'], floor_kinds={'g': 'grass'}, heights=heights)
    _, faces = made_ground.rock_field(zone)
    assert faces[1, 1][0] == faces[2, 1][0] == 1.81, faces


def test_a_cliff_cell_under_a_wood_on_higher_ground_stands_to_that_ground():
    # (the column's far end walks higher, so that the patch is no lid of its own)
    zone = dict(kind='route', cells=['.##'] * 3 + ['.#.'], walls=[' rt'] * 3 + [' r '], floor=['g  '] * 3 + ['g g'], floor_kinds={'g': 'grass'},
                heights=[[31, 31, 81]] * 3 + [[31, 31, 181]])
    _, faces = made_ground.rock_field(dict(zone))
    assert faces[1, 1] == (0.81, 'rock')
    drawn = made_ground.faces(zone, {'r': 1.0}, lambda role: 'bare' if role == 'rock' else 'grass')
    on_the_west = {role for role, sides in drawn.items() if role.startswith('course_') and any(p[0] < 1.6 and p[2] < 2.0 for side in sides for p in side[0])}
    assert on_the_west == {'course_bare'}, on_the_west
