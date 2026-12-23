"""Setup's water step (owner 12-22): Berry Forest's fills hold 2,090,201 triangles of trees, over what `kept_parses` keeps, so each of the step's reads of
the map parsed them all again only to skip them. Its readers that skip a standing piece by its name no longer parse one. A made file."""
import os
import time

import gf2glb
import shore
import wet_rules
import world_fit

GROUND, TREE, WALL = 'grass01_com|g', 'tree001_newsha|t', 'cliff01_com|c'


def made(tmp_path):
    g = gf2glb.GLB()
    prims = []
    flat = [((x, 0.0, 0.0), (x, 0.0, 1.0), (x + 1.0, 0.0, 1.0)) for x in range(3)]
    steep = [((x, 0.0, 2.0), (x + 1.0, 0.0, 2.0), (x + 1.0, 1.0, 2.0)) for x in range(3)]
    trees = [((x * 0.01, 0.0, 3.0), (x * 0.01 + 1.0, 0.0, 3.0), (x * 0.01, 2.0, 3.0)) for x in range(500)]
    for name, tris in ((GROUND, flat), (TREE, trees), (WALL, steep)):
        pos = [v for t in tris for v in t]
        prims.append(dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc([(p[0], p[1]) for p in pos], 'VEC2')),
                          indices=g.acc(list(range(len(pos))), 'SCALAR', comp=5125, target=34963), material=g.material(name, None, False, False, color=(0.4, 0.4, 0.4, 1.0)), mode=4))
    g.j['meshes'].append(dict(primitives=prims))
    g.j['nodes'].append(dict(name='all', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = str(tmp_path / 'm.glb')
    g.save(path)
    os.utime(path, (time.time() - 60,) * 2)
    return path


def test_a_read_without_standing_pieces_is_the_full_read_less_them_and_parses_none(tmp_path):
    path = made(tmp_path)
    full = world_fit.glb_triangles(path, materials=True)
    with world_fit.kept_parses():
        got = world_fit.glb_triangles(path, materials=True, standing=False)
        assert got == [r for r in full if r[1] != TREE.split('|')[0]] and len(got) == 6
        kept = world_fit._kept.cache
        assert sum(len(v) for v in kept.values()) == 6, 'the trees were never made'
        before = world_fit.PARSES
        assert world_fit.glb_triangles(path, materials=True, standing=False) == got and world_fit.PARSES == before
        assert world_fit.glb_triangles(path, materials=True) == full
        assert world_fit.glb_triangles(path, standing=False) == [(n, t) for n, _, t in got]


def test_the_water_steps_readers_parse_no_standing_piece(tmp_path, monkeypatch):
    path = made(tmp_path)
    want = (list(shore._walls([path])), list(shore._grounds([path])), wet_rules.GroundAt([path]).at(0.2, 0.7), wet_rules.bank_triangles([path])[0])
    made_of = []
    real = world_fit._read_triangles
    monkeypatch.setattr(world_fit, '_read_triangles', lambda *a, **k: made_of.extend(real(*a, **k)) or real(*a, **k))
    got = (list(shore._walls([path])), list(shore._grounds([path])), wet_rules.GroundAt([path]).at(0.2, 0.7), wet_rules.bank_triangles([path])[0])
    assert got == want and made_of and not [r for r in made_of if 'tree' in r[1]]


def test_a_map_with_no_water_past_its_edge_reads_no_file_for_what_it_draws_there(monkeypatch):
    monkeypatch.setattr(wet_rules, 'drawn_past', lambda *a: (_ for _ in ()).throw(AssertionError('every triangle of the map was read')))
    fm = dict(tiles=['....', '.WW.'], connections=[])
    assert wet_rules.past_levels(fm, {}, ['no.glb'], dict(water=None), {}) == {}


def test_late_bare_reads_no_piece_it_could_not_count_as_ground(tmp_path, monkeypatch):
    """The late bare pass laid every triangle of a map's trees over the sample grid, to ask only where ground is."""
    import harbour_rules
    import late_bare
    path = made(tmp_path)
    fm = dict(tiles=['....'] * 4, cells=[0] * 16, behaviors=[0] * 16)
    holes = [['0'] * 16 for _ in range(16)]
    full = late_bare.plan([path], fm, holes, 4)
    read = []
    real = harbour_rules.triangles_uv
    monkeypatch.setattr(harbour_rules, 'triangles_uv', lambda *a, **k: read.extend(real(*a, **k)) or real(*a, **k))
    assert late_bare.plan([path], fm, holes, 4) == full and len(read) == 6, len(read)
    assert late_bare.never_ground('tree001_newsha|t', False)
    assert not late_bare.never_ground('shadowtable02_t|grass01_r020d01', False), 'a shadow table over a grass picture is a floor'
    assert not late_bare.never_ground('sea_com|s', False) and not late_bare.never_ground(GROUND, False)


def test_far_reach_reads_the_ground_only(tmp_path, monkeypatch):
    import far_reach
    path = made(tmp_path)
    full = far_reach.measure([path], 1, 1)
    read = []
    real = world_fit._read_triangles
    def counted(*a, **k):
        got = real(*a, **k)
        read.extend(got)
        return got
    monkeypatch.setattr(world_fit, '_read_triangles', counted)
    assert far_reach.measure([path], 1, 1) == full
    assert read and not [r for r in read if not far_reach._ground_name(r[1])]
