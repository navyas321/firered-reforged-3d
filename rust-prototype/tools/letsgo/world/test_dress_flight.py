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


def test_the_second_dresss_floor_takes_a_cast_shadow_as_ground_does_not_as_an_object():
    """BUG-5e1a7c07: the dressed floor wore Let's Go's object shading, which takes a cast shadow all the way to the shadow colour: the south
    wall's shadow lay near-black on Navel Rock Base's walked row. The floor is ground; the set's things stay objects."""
    import gf2glb
    from PIL import Image

    import tempfile
    zone = dict(zone='c', cells=['##', '..', '..'], walls=['rr', '  ', '  '])
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__)
    with tempfile.TemporaryDirectory() as folder:
        _, settings = sinnoh_dress.as_model(drawn, lambda name: Image.new('RGB', (64, 64), (100, 90, 80)), folder)
    assert settings and all(s['shader'] not in gf2glb.OBJECT_SHADERS for s in settings)


def test_the_second_dresss_floor_under_a_boulder_lies_level_with_the_floor_beside_it():
    """BUG-5e1a7c08: the layout held the boulder's cell a quarter higher than the walk round it; the first dress levels it, the second laid its
    floor there at that height: a square plate under Mt. Ember's boulder at (31,14). (Out of doors the floor is now the first dress's own faces; a cave's is laid from the plan.)"""
    cells = ['#######', '#.....#', '#..#..#', '#.....#', '#######']
    zone = dict(zone='c', kind='cave', cells=cells, walls=['rrrrrrr', 'r     r', 'r  w  r', 'r     r', 'rrrrrrr'],
                floor=['ggggggg'] * 5, floor_kinds={'g': 'rock'}, heights=[[650] * 7, [650] * 7, [650, 650, 650, 675, 650, 650, 650], [650] * 7, [650] * 7],
                boulders=[[3, 2, 1, 1]])
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__, floored={(3, 2)}, things={(3, 2)})
    at = {round(p[1], 4) for m in drawn for i in range(0, len(m[1]), 4) for p in m[1][i:i + 4]
          if len({round(q[1], 4) for q in m[1][i:i + 4]}) == 1 and (int(sum(q[0] for q in m[1][i:i + 4]) / 4), int(sum(q[2] for q in m[1][i:i + 4]) / 4)) == (3, 2)}
    assert at == {6.5}, at
