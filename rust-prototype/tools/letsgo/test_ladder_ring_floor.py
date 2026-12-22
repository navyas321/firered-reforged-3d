"""cave-floor-slabs (Mt. Moon B1F's loose tan sheets): round a cave ladder, a walked cell the model draws no floor on takes a quad of the model's own floor.
The ring of nine cells round each ladder was ringed once more where the walk quads are laid, so five by five cells were left to the game's flat fill, beside
the ragged edge of the model's own floor. Made-up map, no game files."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import harbour_rules as hr  # noqa: E402


def test_every_walked_cell_round_a_ladder_gets_a_quad_of_the_floor_but_the_ladders_own():
    fm = dict(tiles=['.' * 7 for _ in range(7)])
    ladder = (3, 3)
    ring = {(x, z) for x in (2, 3, 4) for z in (2, 3, 4)}
    bare = {(x, z) for x in range(1, 6) for z in range(1, 6)}      # the model has no floor here: its opening, reshaped ground
    grid = [[0.0] * 8 for _ in range(8)]
    folder = tempfile.mkdtemp()
    floor = os.path.join(folder, 'floor.glb')
    hr.write_walk(floor, [((x, z), 'rock01_com') for x in range(7) for z in range(7) if (x, z) not in bare], {}, [], grid, 1)
    holes = [[(x, z) in bare for x in range(7)] for z in range(7)]
    keep = area_rules.ladder_keep([dict(warp=list(ladder))], set())
    quads, grass, rates = hr.plan_walk(fm, [floor], grid, holes, 1, cave=True, keep=keep)
    walk = os.path.join(folder, 'walk.glb')
    hr.write_walk(walk, quads, rates, [floor], grid, 1, tiles=fm['tiles'], closed=hr.WALK_CLOSED)
    assert {c for c, _ in quads} == bare - {ladder}
    assert grass == [] and os.path.getsize(walk) > 0
    assert ring - {ladder} <= {c for c, _ in quads}


def test_an_opening_that_moved_with_its_ladder_stays_open():
    assert area_rules.ladder_keep([dict(warp=[3, 3])], {(4, 3)}) == {(3, 3), (4, 3)}


def test_the_importer_lays_and_counts_the_floor_with_these_cells():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert src.count('area_rules.ladder_keep(ladders_kept, open_cells)') == 2
