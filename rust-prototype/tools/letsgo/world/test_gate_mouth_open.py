"""BUG-5e1a7bc5: inside a cave gate's arch a brown rock face stood in front of the gate's black dark: the rock raised about the gate filled
the two rows behind its door. All places made up."""
from world import made_ground


def beach():
    """A wall of shut rock over a walked sand beach, a cave's gate on the door cell (3,4)."""
    cells = ['#######'] * 4 + ['###.###', '.......']
    return dict(zone='made', kind='town', cells=cells, walls=['r' * 7] * 4 + ['rrr rrr', ' ' * 7], heights=[[31] * 7 for _ in cells],
                floor=['       '] * 4 + ['   s   ', 'sssssss'], floor_kinds={'s': 'sand'}, mouths=[[3, 4]])


def test_nothing_of_the_rock_stands_in_the_mouth_of_a_cave_gate():
    tops, faces = made_ground.rock_field(beach())
    stand = {**faces, **{c: (h, 'rock') for c, h in tops.items()}}
    assert [stand[3, z][0] for z in (3, 2)] == [0.31, 0.31], 'the arch is open down to the floor, where the dark stands'
    assert stand[3, 1][0] > 2 and stand[2, 2][0] > 2 and stand[4, 2][0] > 2, 'the rock behind and beside stays as tall as the gate'
