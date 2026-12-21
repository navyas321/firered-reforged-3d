"""BUG-3d511dda: the census of 'cells one walks on with Let's Go geometry standing on them' counts only cells a walk reaches, and never the importer's own floor."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scenery_proof as sp  # noqa: E402
import world_fit  # noqa: E402

FULL = {(sx, sz) for sx in range(4) for sz in range(4)}


def samples_over(*cells):
    return {c: {(c[0] * world_fit.SUB + a, c[1] * world_fit.SUB + b) for a, b in FULL} for c in cells}


def test_a_cell_no_walk_reaches_is_not_counted_and_a_reached_one_is():
    # column 0 open and holds the warp; column 1 is rock; column 2 is a pocket shut in by it (a filler tile outside the cave's wall)
    fm = dict(tiles=['.X.'] * 3, warps=[dict(at=[0, 1])], connections=[])
    got = sp.standing_cells(fm, {}, samples_over((0, 0), (2, 1)), set())
    assert got == [(0, 0)]


def test_a_door_cell_and_a_half_covered_cell_are_not_counted():
    fm = dict(tiles=['...'] * 3, warps=[dict(at=[0, 0])], connections=[])
    half = {(1, 1): set(list(samples_over((1, 1))[(1, 1)])[:7])}
    assert sp.standing_cells(fm, {}, {**samples_over((0, 0)), **half}, {(0, 0)}) == []


def test_the_importers_own_floor_and_rock_files_are_never_counted_as_standing():
    for name in ('victory_road_1f_walk.glb', 'x_fills.glb', 'x_rock.glb', 'x_skirt.glb', 'x_bank.glb', 'x_wet.glb', 'letsgo/x_bed.glb'):
        assert sp.is_importer_floor(name), name
    for name in ('victory_road_1f_0.glb', 'victory_road_1f_1.glb', 'digletts_cave_south_entrance_0.glb', 'route4_3.glb', 'x_door.glb'):
        assert not sp.is_importer_floor(name), name
