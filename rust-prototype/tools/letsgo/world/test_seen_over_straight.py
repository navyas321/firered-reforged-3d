"""Two Island's ball at (39,16): the rock south of it was lowered in its one column alone, a slot two cells deep whose leaning sides read as a
saw's edge where FireRed's cliff runs straight (BUG-5e1a7bc1)."""
from world import made_ground


def test_the_rock_south_of_a_ball_is_lowered_along_its_whole_stretch_of_walk():
    cells = ['########', '......##', '########', '########', '########']
    zone = dict(kind='town', cells=cells, walls=['rrrrrrrr'] * 5, heights=[[0] * 8 for _ in range(5)], tops=['        '] * 3 + ['tttttttt'] * 2,
                pitch=32)
    plain = made_ground.surface(zone, {'r': 1.0})
    seen = made_ground.surface(dict(zone, stood=[(5, 1)]), {'r': 1.0})
    assert plain[10, 4][0] > seen[10, 4][0], (plain[10, 4], seen[10, 4])      # the ball is seen
    for j in range(4, 10):
        assert len({seen[2 * x, j][0] for x in range(6)}) == 1, (j, [seen[2 * x, j][0] for x in range(6)])      # one straight edge along the walk
        assert seen[12, j] == plain[12, j], 'past the walk\'s end the mass stands whole'
