"""BUG-5e1a7bee, Navel Rock: a wedge of rock stood before a ladder's foot. A way in a cave stands the rock beside it upright, but the rock
on its camera side (south of it, facing north) leans like the rock beside it: standing alone, its neighbour's lean ended in a triangle before
the ladder. The first two places are made up; the last test holds the two places'
own figures."""
import made_ground

CELLS = ['#######', '##...##', '##...##', '#######']
ZONE = dict(zone='made', kind='cave', width=7, height=4, cells=CELLS, heights=[[0] * 7] * 4, floor=[' ' * 7] * 4,
            walls=['rrrrrrr', 'rr   rr', 'rr   rr', 'rrrrrrr'], doors=[dict(id='made:door:0', cells=[[4, 2]], dir=None)])


def test_the_rock_south_of_a_ladder_leans_like_the_rock_beside_it():
    sides = made_ground.sides(ZONE, {'r': 1})
    south = {s['start']: s['lean'] for s in sides if s['turn'] == 180 and s['line'] == 3.0}
    assert south and set(south.values()) == {made_ground.LEAN}, south


def test_a_way_s_own_flanks_and_back_stand_upright_still():
    zone = dict(ZONE, width=5, cells=['#####', '##.##', '#...#', '#####'], heights=[[0] * 5] * 4, floor=[' ' * 5] * 4,
                walls=['rrrrr', 'rr rr', 'r   r', 'rrrrr'], doors=[dict(id='made:door:0', cells=[[2, 1]], dir=None)])
    sides = made_ground.sides(zone, {'r': 1})
    for turn, cell in ((90, (1, 1)), (270, (3, 1)), (0, (2, 0))):
        leans = [s['lean'] for s in sides if s['turn'] == turn and s['cell'] == cell]
        assert leans and set(leans) == {0}, (turn, cell, leans)


def place(rows, walls, height, door):
    """A cave of `rows` (cells) and `walls`, flat at `height` hundredths, its one way at `door`."""
    wide, deep = len(rows[0]), len(rows)
    return dict(ZONE, width=wide, height=deep, cells=rows, walls=walls, heights=[[height] * wide] * deep, floor=[' ' * wide] * deep,
                doors=[dict(id='made:door:0', cells=[list(door)], dir=None)])


# Navel Rock as its zone files say it: Summit Path 5F whole, the rows 18 to 22 of the Base.
SUMMIT_PATH_5F = place(['#######', '#######', '##..###', '##..###', '##...##', '#######', '#######'],
                       ['rrrrrrr', 'rrrrrrr', 'rr  rrr', 'rr  rrr', 'rr   rr', 'rrrrrrr', 'rrrrrrr'], 0, (4, 4))
BASE = place(['#########...#########', '##########..#########', '########......#######', '#########....########', '#####################'],
             ['rrrrrrrrr   rrrrrrrrr', 'rrrrrrrrrr  rrrrrrrrr', 'rrrrrrrr      rrrrrrr', 'rrrrrrrrr    rrrrrrrr', 'rrrrrrrrrrrrrrrrrrrrr'],
             31, (13, 2))


def test_no_rock_face_stands_on_the_camera_s_side_of_a_ladder_s_foot():
    for name, zone in (('summit path 5f', SUMMIT_PATH_5F), ('base', BASE)):
        (x, z), = zone['doors'][0]['cells']
        floor, line = zone['heights'][z][x] / 100, z + 1
        stood = [face for faces in made_ground.faces(zone, {'r': 1}).values() for face in faces
                 if any(abs(p[2] - line) < 1e-6 and x < p[0] < x + 1 and p[1] > floor + 1e-6 for p in face)]
        assert not stood, (name, stood)
