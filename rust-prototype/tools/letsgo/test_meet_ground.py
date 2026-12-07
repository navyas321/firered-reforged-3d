"""R2 / R3 (receipts 12-06 #7): the ground meets a placed building and no part of one stays below it; a door's recess (R1)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402


def box_building(x0, x1, z0, z1, y1=1.0):
    """One building part: a floor (two triangles at y 0) and a wall (a front face), in cells."""
    floor = [((x0, 0.0, z0), (x1, 0.0, z0), (x1, 0.0, z1)), ((x0, 0.0, z0), (x1, 0.0, z1), (x0, 0.0, z1))]
    front = [((x0, 0.0, z1), (x1, 0.0, z1), (x1, y1, z1)), ((x0, 0.0, z1), (x1, y1, z1), (x0, y1, z1))]
    tris = [('bm_comwall01', t) for t in floor + front]
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    return dict(key=(1, 0), kind='building', tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)))


def test_the_ground_meets_a_building_and_nothing_stays_sunk():
    res, w, h = 2, 12, 12
    grid = [[0.5] * (w * res) for _ in range(h * res)]            # the ground stands half a cell above the building's floor
    part = box_building(4.0, 8.0, 3.0, 6.0)
    ground = lambda x, z: grid[min(h * res - 1, max(0, int(round((z + 0.5) * res - 0.5))))][min(w * res - 1, max(0, int(round((x + 0.5) * res - 0.5))))]
    # Before: the building's foundation is under the ground by 0.5: sunk parts, the whole of it.
    assert area_rules.sunk_parts([part], (0, 0), (0, 0), 1.0, 0.0, ground)
    changed = area_rules.meet_ground(grid, res, w, h, [part], (0, 0), (0, 0), 1.0, 0.0, [(5, 6), (6, 6)])
    assert changed
    # Under the foundation and on the apron the ground is at the floor; far away it is as it was; between it eases.
    assert grid[int((4.5 + 0.5) * res)][int((5.0 + 0.5) * res)] == 0.0           # inside the plan
    assert grid[int((6.0 + 0.5) * res)][int((5.0 + 0.5) * res)] == 0.0           # the apron cell in front of the door
    assert grid[int((1.0 + 0.5) * res)][int((1.0 + 0.5) * res)] == 0.5           # a cell far off
    ring = grid[int((7.0 + 0.5) * res)][int((5.0 + 0.5) * res)]            # one cell past the apron
    assert 0.0 < ring < 0.5
    # After: no part of it is below the ground.
    assert area_rules.sunk_parts([part], (0, 0), (0, 0), 1.0, 0.0, ground) == []


def test_a_door_set_back_in_its_front_is_a_recess_not_a_depth_of_the_building():
    # A front 1.3 cells before the door's slab (a gate's wings): the recess is that, and 0 for a door that is the front.
    part = box_building(0.0, 4.0, 3.0, 6.0)
    import import_letsgo_field as f
    down = dict(opening='down', bbox=(1.5, 2.5, 4.6, 4.7))
    assert abs(f.door_recess([part], (2.0, 4.7), down) - 1.3) < 1e-6
    assert f.door_recess([part], (2.0, 6.0), down) == 0.0
    # Steps lying wholly in front of the door's wall are no wall: the recess is that of the walls.
    steps = box_building(1.0, 3.0, 5.0, 7.0)
    assert abs(f.door_recess([part, steps], (2.0, 4.7), down) - 1.3) < 1e-6
