"""BUG-85f4b3db: the jetty's end face hung half a cell past the deck over the water, a lone plank. Made-up file, no game files."""
import os
import tempfile

import harbour_rules
import world_fit
from test_low_over_walked import write


def test_a_plank_half_a_cell_past_the_deck_stands_on_its_edge_and_the_rest_stays():
    path = os.path.join(tempfile.mkdtemp(), 't.glb')
    # the deck's cells are z 0..2 (edges -0.5 .. 2.5); the model's planks lie half a cell south of them; a house stands far off
    write(path, [('roadbrige02_area09', [(0.0, 0.0, -0.2, 0.0, 0.0, 3.0)]), ('house01_wall', [(0.0, 0.0, 0.0, 1.0, 3.0, 3.0)])])
    assert harbour_rules.planks_onto_deck(path, {(0, 0), (0, 1), (0, 2)}) > 0
    zs = {}
    for _, mat, tri in world_fit.glb_triangles(path, materials=True):
        zs.setdefault(mat.split('|')[0], []).extend(v[2] for v in tri)
    assert max(zs['roadbrige02_area09']) == 2.5 and min(zs['roadbrige02_area09']) == 0.0 and max(zs['house01_wall']) == 3.0
