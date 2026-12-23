"""V10 (BUG-ba8e76dc): a cave's way in under the sky that no gate of Let's Go fits is a black doorway in its rock, never nothing. A made-up map, no game files."""
import hashlib
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gate_opening  # noqa: E402
import sevii_fronts  # noqa: E402
import world_fit  # noqa: E402

DOOR = world_fit.MB_CAVE_DOOR


def made_fm(behaviour=DOOR, rows=('XXXXX', 'XX.XX', '.....')):   # (world.json's letters: X blocked, . open, W water)
    w, h = len(rows[0]), len(rows)
    behaviours = [0] * (w * h)
    behaviours[1 * w + 2] = behaviour
    return dict(tiles=list(rows), behaviors=behaviours)


def test_a_door_in_a_notch_of_the_rock_faces_the_way_one_walks_in_from():
    op = gate_opening.notch(made_fm(), (2, 1))
    assert op['axis'] == 2 and op['sign'] == 1 and op['lat'] == (1.5, 2.5) and op['front'] == 1.5
    assert op['depth'][0] < 0.5 < op['depth'][1], "the rock at the doorway's back is cleared"
    assert gate_opening.goes(op, 0.0, 2.0, 1.2, 0.5) and not gate_opening.goes(op, 0.0, 2.0, 0.2, 0.5) and not gate_opening.goes(op, 0.0, 3.2, 1.2, 0.5)


def test_only_a_cave_door_walled_on_three_sides_is_a_notch():
    assert gate_opening.notch(made_fm(behaviour=0), (2, 1)) is None
    assert gate_opening.notch(made_fm(rows=('XXXXX', 'X...X', '.....')), (2, 1)) is None, 'open ground, not a notch'


def test_the_step_writes_a_black_doorway_for_each_way_in_no_building_stands_at(tmp_path):
    fm = made_fm()
    entries = [dict(at=(2.0, 1.0), cells=[(2, 1)], kind='cave'), dict(at=(0.0, 2.0), cells=[(0, 2)], kind='house')]
    openings, records, lines = sevii_fronts.bare_mouths(str(tmp_path), 'made', fm, entries, [[2.0, 1.0], [0.0, 2.0]], lambda x, z: 0.5)
    assert [(o['lat'], floor) for o, floor in openings] == [((1.5, 2.5), 0.5)]
    (got,) = records
    assert got['path'] == 'letsgo/made_mouth_2_1.glb' and got['building']
    file = tmp_path / 'made_mouth_2_1.glb'
    assert got['sha256'] == hashlib.sha256(file.read_bytes()).hexdigest()
    tris = world_fit.glb_triangles(str(file), materials=True)
    assert {m for _, m, _ in tris} == {'dark_inside'}
    pts = [v for _, _, t in tris for v in t]
    assert min(p[0] for p in pts) == 1.5 and max(p[0] for p in pts) == 2.5, "one cell wide, the door's own"
    assert 0.5 <= min(p[2] for p in pts) and max(p[2] for p in pts) < 0.6, "at the back of the door cell, the walk in is open"
    assert min(p[1] for p in pts) == 0.5 and abs(max(p[1] for p in pts) - 0.5 - gate_opening.NOTCH_HIGH) < 1e-5
    assert len(lines) == 1 and '(2, 1)' in lines[0]


def test_a_way_in_that_has_its_building_gets_no_second_doorway(tmp_path):
    entries = [dict(at=(2.0, 1.0), cells=[(2, 1)], kind='cave')]
    assert sevii_fronts.bare_mouths(str(tmp_path), 'made', made_fm(), entries, [], lambda x, z: 0.0) == ([], [], [])
