"""sea-foam-gap (1.3.2): a sea shore edge whose own foam Let's Go has 1.5 to 4 cells away got none. It now gets a strip when that foam is of the same shore: its
nearest FireRed shore edge faces the way ours does and it stands no more than 0.75 out on our water side. Foam of another bank, round a corner, or out on the
sea gives none. Made-up coasts, the wet step run to its end."""
import json
import os
import tempfile

import wet_rules
from test_sevii_foam_stray import foam_quad
from test_wet_rules import fm_of


def run(tiles, quads):
    """The wet step over one made map whose model foam is `quads` (x0, x1, z0, z1), in pieces of half a cell; the shore edges a laid strip serves."""
    folder = tempfile.mkdtemp()
    names = []
    for k, (x0, x1, z0, z1) in enumerate(quads):
        along_x = x1 - x0 >= z1 - z0
        for n in range(int(round(2 * (x1 - x0 if along_x else z1 - z0)))):
            name = 'sea_%d_%d.glb' % (k, n)
            foam_quad(folder, name, x0 + n / 2, x0 + (n + 1) / 2, z0, z1) if along_x else foam_quad(folder, name, x0, x1, z0 + n / 2, z0 + (n + 1) / 2)
            names.append(name)
    w, h = len(tiles[0]), len(tiles)
    json.dump(dict(res=1, width=w, height=h, grid=[[0.0] * (w + 1) for _ in range(h + 1)], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + n, sha256='old') for n in names])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
    strips = wet_rules.foam_triangles([os.path.join(folder, 't_foam.glb')])
    water = {(x, z) for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'W'}
    return {e for e in wet_rules.pond_edges(tiles, water) if wet_rules.edge_served(e[0], e[1], strips)}


NORTH_COAST = ['............', '............', 'WWWWWWWWWWWW', 'WWWWWWWWWWWW', 'WWWWWWWWWWWW']


def north(*xs):
    return {((x, 2), (0, -1)) for x in xs}


def test_the_same_shore_a_run_of_foam_that_stops_short_gets_its_strip():
    # the model's foam lies on the line from x -0.5 to 2.5; the edges 1.5 to 4 cells on had none
    laid = run(NORTH_COAST, [(-0.5, 2.5, 1.5, 1.9)])
    assert north(4, 5) <= laid, laid
    assert not north(9, 10, 11) & laid, 'more than 4 cells off: nothing'


def test_the_same_shore_with_their_waterline_inland_of_ours_gets_its_strip():
    laid = run(NORTH_COAST, [(-0.5, 2.5, 0.2, 0.6)])
    assert north(4) <= laid, laid


def test_the_other_bank_of_a_channel_gives_no_strip():
    channel = ['......', 'WWWWWW', 'WWWWWW', 'WWWWWW', '......']      # banks at z 0.5 and 3.5
    laid = run(channel, [(-0.5, 5.5, 3.1, 3.5)])
    assert not {((x, 1), (0, -1)) for x in range(6)} & laid, laid


def test_foam_round_a_corner_gives_no_strip():
    corner = ['........', '........', 'WWWWWW..', 'WWWWWW..', 'WWWWWW..', 'WWWWWW..', 'WWWWWW..']      # the east bank at x 5.5, the north at z 1.5
    laid = run(corner, [(5.1, 5.5, 4.5, 6.5)])
    assert not {((x, 2), (0, -1)) for x in range(6)} & laid, laid


def test_foam_out_on_the_sea_side_of_the_line_gives_no_strip():
    laid = run(NORTH_COAST, [(-0.5, 2.5, 2.5, 2.9)])      # 1.0 to 1.4 out from the line
    assert not north(5, 6) & laid, laid
