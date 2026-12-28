"""BUG-5e1a7bdb: the second dress laid its floor, a ramp, under the flight Let's Go's steps stand on, and the ramp cut up between the steps as
brown slabs (Mt. Ember's summit)."""
import sinnoh_dress
from test_sinnoh_dress import MESHES, piece


def test_the_second_dress_lays_no_floor_where_the_first_dresss_steps_stand():
    cells = ['.....', '.....', '.....', '.....']
    zone = dict(zone='c', kind='cave', cells=cells, floor=['ggggg', 'ggxgg', 'ggxgg', 'ggggg'], floor_kinds={'g': 'cave', 'x': 'stairs'},
                walls=['     '] * 4, heights=[[0] * 5, [0, 0, -25, 0, 0], [0, 0, -75, 0, 0], [0, 0, -100, 0, 0]])
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    stood = {(2, 1), (2, 2)}      # the step pieces
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__, things=stood)
    over = {(int(sum(p[0] for p in m[1][i:i + 4]) / 4), int(sum(p[2] for p in m[1][i:i + 4]) / 4)) for m in drawn for i in range(0, len(m[1]), 4)}
    assert not over & stood, over & stood
    assert {(1, 1), (2, 0), (2, 3)} <= over      # the ground beside and past the flight stays
    # a flight nothing stands on keeps its ground: no hole
    bare = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__)
    assert stood <= {(int(sum(p[0] for p in m[1][i:i + 4]) / 4), int(sum(p[2] for p in m[1][i:i + 4]) / 4)) for m in bare for i in range(0, len(m[1]), 4)}
