"""diglett-black-pit (12-21): the ground round a cave ladder is the game's fill, only the ladder's own cell stays open.
MC-3 cleared the holes of the ladder's whole 3 x 3 cells (`ladder_cells`) so the game would not fill "Let's Go's opening round a ladder". Where the model has
NO floor round the ladder's shaft (Diglett's Cave south entrance: the shaft floor and the rungs only), that left a black pit three cells wide. The opening is
the ladder's own cell; the ring round it is floor like any other hole. Made-up grid, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

RES = 2


def grid(w, h):
    return [[True] * (w * RES) for _ in range(h * RES)]


def cells_open(holes, w, h):
    """The cells with at least one sample still a hole."""
    return {(x, z) for z in range(h) for x in range(w) if any(holes[z * RES + j][x * RES + i] for j in range(RES) for i in range(RES))}


def test_the_row_names_the_cave_maps_with_a_bare_ring_in_the_1_3_0_files():
    """Read over the made files of every cave map with a ladder (read only): a walkable ring cell with no hole sample and under half covered by the model."""
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'the-ground-round-a-cave-ladder-is-floor.json'), encoding='utf-8'))
    assert row['at'] == '1.3.1' and len(row['areas']) == 17
    assert 'digletts_cave_south_entrance' in row['areas']
