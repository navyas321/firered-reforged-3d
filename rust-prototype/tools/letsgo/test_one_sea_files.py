"""one-sea: a sea map's made files draw no open sea; inland water, rocks and the foam stay. Made-up map and files, no game files."""
import os
import tempfile

import one_sea_files
import world_fit
from test_low_over_walked import write

SEA, FOAM, ROCK = 'sea_com', 'wave_com', 'searock02_com'
ALL_WATER = dict(tiles=['WW', 'WW'], cells=[1, 1, 1, 1], border=[1, 1, 1, 1], tilesets=['a', 'b'])
LAND = dict(tiles=['..', '..'], cells=[2, 2, 2, 2], border=[2, 2, 2, 2], tilesets=['a', 'b'])


def box(y):
    return (-0.4, 0.4, y, y, -0.4, 0.4)


def mats(path):
    out = {}
    for _, mat, tri in world_fit.glb_triangles(path, materials=True):
        area = max(v[0] for v in tri) - min(v[0] for v in tri) + max(v[2] for v in tri) - min(v[2] for v in tri)
        out.setdefault((mat.split('|')[0], area > 0), []).append(tri)
    return out


def run(fm):
    out = tempfile.mkdtemp()
    for name, things in (('t_0.glb', [(SEA, [box(-0.5)]), (ROCK, [box(-0.5)])]), ('t_1.glb', [(SEA, [box(1.0)])]),
                         ('t_water.glb', [(SEA, [box(-0.5)])]), ('t_foam.glb', [(FOAM, [box(-0.31)])])):
        write(os.path.join(out, name), things)
    entry = dict(scenes=[dict(path='letsgo/%s' % n, sha256='old') for n in ('t_0.glb', 't_1.glb', 't_water.glb', 't_foam.glb')])
    n = one_sea_files.apply(out, entry, fm, {'t': fm}, log=lambda s: None)
    return out, entry, n


def test_a_sea_map_draws_no_open_sea_and_keeps_rocks_foam_inland_water_and_the_look():
    out, entry, n = run(ALL_WATER)
    assert n > 0
    assert not [k for k in mats(os.path.join(out, 't_0.glb')) if k[0] == SEA] and (ROCK, True) in mats(os.path.join(out, 't_0.glb'))
    assert (SEA, True) in mats(os.path.join(out, 't_1.glb')), 'water above the sea is inland'
    assert list(mats(os.path.join(out, 't_water.glb'))) == [(SEA, False)], 'one triangle of no area carries the look'
    assert (FOAM, True) in mats(os.path.join(out, 't_foam.glb'))
    assert [e['sha256'] == 'old' for e in entry['scenes']] == [False, True, False, True]


def test_a_land_map_keeps_its_water():
    out, _, n = run(LAND)
    assert n == 0 and (SEA, True) in mats(os.path.join(out, 't_water.glb'))


def test_a_wave_card_on_the_sea_goes_whole():
    """A wave ring round a sea rock rises from the sea to 0.27 over it (Route 20's sea_rock wave cards): all of it goes, never its lower half only."""
    out = tempfile.mkdtemp()
    write(os.path.join(out, 't_0.glb'), [(FOAM, [(-0.4, 0.4, -0.5, -0.23, -0.4, 0.4)])])
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    one_sea_files.apply(out, entry, ALL_WATER, {'t': ALL_WATER}, log=lambda s: None)
    assert entry['scenes'] == [] and not os.path.exists(os.path.join(out, 't_0.glb'))


def test_a_file_that_held_nothing_but_sea_is_listed_no_longer():
    """BUG-2eb0e4f3: a file left with nothing to draw is never fitted by the game, which then waits for it without end (route11_3.glb, "(not fitted)"). It
    goes, and the list loses it; the water file stays for the look."""
    out = tempfile.mkdtemp()
    for name, things in (('t_0.glb', [(ROCK, [box(-0.5)])]), ('t_1.glb', [(SEA, [box(-0.5)])]), ('t_water.glb', [(SEA, [box(-0.5)])])):
        write(os.path.join(out, name), things)
    entry = dict(scenes=[dict(path='letsgo/%s' % n, sha256='old') for n in ('t_0.glb', 't_1.glb', 't_water.glb')])
    one_sea_files.apply(out, entry, ALL_WATER, {'t': ALL_WATER}, log=lambda s: None)
    assert [e['path'] for e in entry['scenes']] == ['letsgo/t_0.glb', 'letsgo/t_water.glb']
    assert not os.path.exists(os.path.join(out, 't_1.glb')) and os.path.exists(os.path.join(out, 't_water.glb'))
