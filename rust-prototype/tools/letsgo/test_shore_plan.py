"""shore-one-plan (design-banks-1222, D-1349): one outline per water body, one drawer per side, one material per run, one bed height. Made-up maps, no game file."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import json
import pytest
import wet_rules  # noqa: E402
import register_areas  # noqa: E402
import shore  # noqa: E402

LEVEL = -0.5
RES = 4


def scene(name, walls=(), tops=()):
    """A scene file: `walls` [(material, x0, z0, x1, z1, foot, top)] as two steep triangles each, `tops` [(material, cell)] flat quads at 0."""
    import wet_rules
    folder = tempfile.mkdtemp()
    out = []
    for n, (mat, x0, z0, x1, z1, foot, top) in enumerate(walls):
        p = os.path.join(folder, '%s_w%d.glb' % (name, n))
        src = os.path.join(folder, 's%d.glb' % n)
        hr.write_walk(src, [((0, 0), mat)], {}, [], [[0.0] * 8], 1)
        wet_rules.write_bank(p, [((x0, z0), (x1, z1), top, top, foot, (0, 1) if z0 == z1 else (1, 0))], src, mat)
        out.append(p)
    for n, (mat, cell) in enumerate(tops):
        p = os.path.join(folder, '%s_t%d.glb' % (name, n))
        hr.write_walk(p, [(cell, mat)], {}, [], [[0.0] * (16 * RES) for _ in range(16 * RES)], RES)
        out.append(p)
    return out


def fm_of(rows):
    return dict(id='made_up', tiles=list(rows))


def heights_of(rows, lift=()):
    grid = [[0.0] * (len(rows[0]) * RES) for _ in range(len(rows) * RES)]
    for (x, z), y in lift:
        for j in range(z * RES, (z + 1) * RES):
            for i in range(x * RES, (x + 1) * RES):
                grid[j][i] = y
    return dict(res=RES, grid=grid)


def run_plan(rows, files, land, lift=(), decked=None):
    fm = fm_of(rows)
    levels = {(x, z): LEVEL for z, r in enumerate(rows) for x, c in enumerate(r) if c == 'W'}
    return shore.plan(fm, files, heights_of(rows, lift), levels, land, decked=decked)


POND = ['.....', '.WWW.', '.WWW.', '.....']
SOIL = 'soil05_com|soil01_com_soil'


def land_of(rows, name):
    return {(x, z): name for z, r in enumerate(rows) for x, c in enumerate(r) if c != 'W'}


def test_every_shore_edge_has_one_drawer_and_the_beds_are_at_one_height():
    got = run_plan(POND, scene('a', walls=[(SOIL.split('|')[0], 0.5, 0.5, 3.5, 0.5, -1.0, 0.0)]), land_of(POND, 'grass01_com'))
    assert len(got['edges']) == 10
    assert {e['source'] for e in got['edges'] if e['d'] == (0, -1)} == {'model'}, 'the whole north side is shut by the model: nothing is made there'
    assert {e['source'] for e in got['edges'] if e['d'] != (0, -1)} == {'made'}
    assert set(got['beds'].values()) == {LEVEL - 0.3}
    assert all(e['bottom'] == LEVEL - 0.3 for e in got['edges'])


def test_a_side_the_model_shuts_only_in_part_is_made_whole():
    got = run_plan(POND, scene('b', walls=[(SOIL.split('|')[0], 0.5, 0.5, 2.5, 0.5, -1.0, 0.0)]), land_of(POND, 'grass01_com'))
    assert {e['source'] for e in got['edges'] if e['d'] == (0, -1)} == {'made'}, 'two of three edges shut: the side is made, never half and half'


def test_a_run_goes_round_the_corners_with_one_material_and_its_faces_share_their_ends():
    got = run_plan(POND, scene('c', walls=[('cliff01_com', 0.5, 0.5, 0.5, 2.5, -1.0, 0.0)]), land_of(POND, 'grass01_com'))
    made = [r for r in got['runs'] if r['source'] == 'made']
    assert len(made) == 1 and made[0]['material']
    ends = {}
    for e in made[0]['edges']:
        for p, t in zip((e['a'], e['b']), e['tops']):
            ends.setdefault((round(p[0], 3), round(p[1], 3)), set()).add(t)
    assert all(len(v) == 1 for v in ends.values()), 'two faces at one point have one top there'


def test_sand_wears_sand_however_much_cliff_the_map_has():
    rows = ['.....', '.WWW.', '.....']
    files = scene('d', walls=[('cliff01_com', 9.0, 9.0, 12.0, 9.0, -1.0, 0.0), ('cliff01_com', 9.0, 11.0, 12.0, 11.0, -1.0, 0.0)],
                  tops=[('sevii_floor_sand', (0, 0))])
    got = run_plan(rows, files, land_of(rows, 'sevii_floor_sand'))
    assert [r['material'][1].split('|')[0] for r in got['runs'] if r['source'] == 'made'] == ['sevii_floor_sand']


def test_a_ledge_breaks_the_run_and_the_step_is_closed_by_the_higher_top():
    rows = ['......', '.WWWW.', '......']
    files = scene('e', walls=[('cliff01_com', 9.0, 9.0, 12.0, 9.0, -1.0, 0.0)])
    got = run_plan(rows, files, land_of(rows, 'soil05_com'), lift=[((3, 0), 1.0), ((4, 0), 1.0)])
    north = sorted((e for e in got['edges'] if e['d'] == (0, -1)), key=lambda e: e['water'][0])
    assert [max(e['tops']) for e in north] == [0.0, 0.0, 1.0, 1.0]
    assert len([r for r in got['runs'] if r['source'] == 'made']) >= 2


def test_a_decked_edge_has_no_face_and_keeps_its_bed():
    got = run_plan(POND, scene('f', walls=[('cliff01_com', 9.0, 9.0, 12.0, 9.0, -1.0, 0.0)]), land_of(POND, 'soil05_com'),
                   decked=lambda x, z: z < 0.5)
    assert {e['source'] for e in got['edges'] if e['d'] == (0, -1)} == {'none'}
    assert (1, 1) in got['beds']


def test_lay_writes_one_face_an_edge_on_the_bed_with_a_picture_that_rises_and_a_bed_that_is_no_cliff():
    import world_fit
    rows = POND
    files = scene('g', walls=[('cliff01_com', 9.0, 9.0, 12.0, 9.0, -1.0, 0.0)], tops=[('soil05_com', (0, 0))])
    got = run_plan(rows, files, land_of(rows, 'soil05_com'))
    out = tempfile.mkdtemp()
    bank, bed = os.path.join(out, 'bank.glb'), os.path.join(out, 'bed.glb')
    infos = shore.lay(got, files, heights_of(rows), bank, bed, {}, len(rows[0]), len(rows))
    assert infos['bank'] and infos['bed']
    faces = hr.triangles_uv(bank)
    assert len(faces) == 2 * len(got['edges'])
    assert {round(min(v[1] for v in t), 3) for _, t, _ in faces} == {LEVEL - 0.3}
    for _, tri, uv in faces:
        (y0, v0), (y1, v1) = min((p[1], q[1]) for p, q in zip(tri, uv)), max((p[1], q[1]) for p, q in zip(tri, uv))
        assert abs(v1 - v0) >= 0.2 * (y1 - y0) - 1e-6, 'the picture rises with height'
    under = [(m, t) for _, m, t in world_fit.glb_triangles(bed, materials=True)]
    assert under and {round(v[1], 3) for _, t in under for v in t} == {LEVEL - 0.3}
    assert not any((m or '').startswith('cliff') for m, _ in under)


def test_a_face_under_a_deck_on_both_sides_is_not_made_though_ground_is_drawn_there():
    rows = POND
    got = shore.plan(fm_of(rows), scene('h', tops=[('soil05_com', (0, 0))]), heights_of(rows), {(x, 1): LEVEL for x in (1, 2, 3)}, land_of(rows, 'soil05_com'),
                     deck_over=lambda x, z: z < 1.0)
    assert {e['source'] for e in got['edges'] if e['d'] == (0, -1)} == {'none'}


def test_the_foam_goes_round_an_eased_corner():
    tiles = fm_of(['...', '.W.', '...'])['tiles']
    row = lambda x0, z0, x1, z1, n: (x0, z0, x1, z1, 0.3, 0.0, 0.0, 'foam', 'f.glb', n)
    got = shore.eased_foam([row(0.5, 0.5, 1.5, 0.5, (0, 1)), row(0.5, 0.5, 0.5, 1.5, (1, 0))], tiles)
    corner = [s for s in got if s[9][0] and s[9][1]]
    assert corner and len(got) == 2 + len(corner)
    for s in corner:
        ends = {(round(a[i], 3), round(a[i + 1], 3)) for a in got if not (a[9][0] and a[9][1]) for i in (0, 2)}
        assert (round(s[0], 3), round(s[1], 3)) in ends or (round(s[2], 3), round(s[3], 3)) in ends


def test_an_inland_pond_just_under_its_lawn_gets_faces_of_the_lawns_earth_from_the_lawn_down():
    # BUG-5b7982dc (Berry Forest): the maker stands the pond 0.12 under its shore (stand_in.island_water); the faces run from the lawn to the bed
    got = shore.plan(fm_of(POND), scene('b', tops=[('grass01_com_soil01_com', (0, 0))]), heights_of(POND, [((x, z), 0.5) for x in range(5) for z in range(4) if POND[z][x] != 'W']), {(x, z): 0.38 for x in (1, 2, 3) for z in (1, 2)},
                     {c: 'grass01_com_soil01_com' for c in land_of(POND, 'x')})
    assert {(e['source'], e['bottom'], tuple(e['tops'])) for e in got['edges']} == {('made', 0.08, (0.5, 0.5))}
    assert got['runs'] and all(not r['material'][0].split('|')[-1].startswith('grass') for r in got['runs'])


WORLD = register_areas.world()

@pytest.mark.parametrize('mid,at', [('green_path', (68, 5)), ('kindle_road', (16, 23)), ('memorial_pillar', (15, 28)), ('outcast_island', (16, 22))])
def test_every_shore_edge_of_a_made_island_gets_its_foam_strip(mid, at):
    # 1.3.3's pictures: foam missing or two strips only (the model's sea had none there, and only foam that had been was replaced)
    tiles = [row[max(0, at[0] - 4):at[0] + 5] for row in WORLD[mid]['tiles'][max(0, at[1] - 4):at[1] + 5]]
    donor = (500.0, 500.0, -0.5, -0.4, 0.3, 'wave_com', 'donor.glb', (500.0, 500.0, 500.0, 500.0))
    strips = wet_rules.shore_strips(tiles, [], [], donor=donor)
    got = {(round((s[0] + s[2]) / 2, 2), round((s[1] + s[3]) / 2, 2)) for s in strips}
    want = {(x + dx * 0.5, z + dz * 0.5) for z, row in enumerate(tiles) for x, c in enumerate(row) if c == 'W' for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))
            if 0 <= x + dx < len(row) and 0 <= z + dz < len(tiles) and tiles[z + dz][x + dx] != 'W'}
    assert want and want <= got, sorted(want - got)


@pytest.mark.parametrize('paved, want', [((1, 2, 3), {'paving'}), ((1,), {'paving', 'lawn'})])
def test_a_quays_wall_wears_one_picture_where_the_models_lawn_lies_under_its_paving(paved, want):
    # Vermilion's pier front (14, 11): one straight side, paved, with the model's lawn under part of the paving
    rows = ['......', '.WWWW.', '......']
    land = land_of(rows, SOIL)
    land.update({(x, 0): 'tile01_01_area05|tile' for x in paved})
    land.update({(x, 0): 'grass01_com|grass01_com' for x in range(1, 5) if x not in paved})
    got = run_plan(rows, scene('quay'), land)
    north = [e for e in got['edges'] if e['water'][1] == 1 and e['d'] == (0, -1)]
    assert len(north) == 4 and {e['class'] for e in north} == want, [(e['water'], e['class']) for e in north]



def test_the_banks_plan_runs_over_every_water_map_of_the_game():
    """Review of #1699: the plan was tried on the first 11 water maps only. Every map with water: its own cells, one level, flat heights, no model."""
    import json
    import game_data
    with open(game_data.data_file('world.json', os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))), encoding='utf-8') as f:
        maps = json.load(f)['maps']
    ran = 0
    for fm in maps:
        w, d = len(fm['tiles'][0]), len(fm['tiles'])
        levels = {(x, z): LEVEL for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'}
        if not levels:
            continue
        got = shore.plan(fm, [], dict(res=1, grid=[[0.0] * w for _ in range(d)]), levels, {})
        assert set(got['beds']) == set(levels), fm['id']
        ran += 1
    assert ran > 11, ran


def test_the_maps_triangles_are_read_once_for_every_run_of_a_plan(monkeypatch):
    """The follow of 12-22 stood in its water pass: every made run read every triangle of the map twice for its picture (Route 23: 438 s a map)."""
    calls = []
    real = wet_rules.bank_triangles
    monkeypatch.setattr(wet_rules, 'bank_triangles', lambda files: calls.append(1) or real(files))
    rows = ['.......', '.WW.WW.', '.WW.WW.', '.......']      # two water bodies: two runs at least
    got = run_plan(rows, scene('r', walls=[('cliff01_com', 0, 0, 1, 0, -1.0, 0.0)], tops=[('soil05_com', (0, 0))]), land_of(rows, 'soil05_com'))
    assert len(got['runs']) >= 2 and all(r['material'] for r in got['runs'])
    assert len(calls) == 1


def test_a_triangle_is_tried_only_against_the_made_edges_whose_band_it_could_lie_in(monkeypatch):
    """The same water pass: `drop_behind` tried every triangle of a map against every made edge."""
    wall = scene('far', walls=[('cliff01_com', 3, 0, 4, 0, -0.5, 0.0), ('cliff01_com', 30, 30, 31, 30, -0.5, 0.0)])
    edges = [dict(a=(float(x), 0.0), b=(x + 1.0, 0.0), d=(0, 1), tops=[0.0, 0.0], bottom=-0.8, source='made') for x in range(20)]
    tried = []
    real = shore._side_pieces
    monkeypatch.setattr(shore, '_side_pieces', lambda e, tri, top: tried.append(1) or real(e, tri, top))
    assert shore.drop_behind(wall[0], edges) == 2, 'the two triangles of the wall on the edge still go'
    assert len(tried) <= 8, len(tried)
    del tried[:]
    assert shore.drop_behind(wall[1], edges) == 0 and not tried, 'a wall far from every edge is tried against none'


def test_a_made_face_asks_only_the_walls_beside_it_for_one_that_rises(monkeypatch):
    """Setup's water step (owner 12-22): every made face of a map was tried against every steep triangle of it (Route 23: 24 x 160 cells)."""
    rows = ['........................'] * 2 + ['....WWWWWWWW............'] * 150 + ['........................'] * 8
    # walls all over the land, and on the water's west side (the line x = 3.5 of the shore) walls that rise from 0.3 over it
    walls = [((x, -1.0, z), (x, 0.0, z + 0.2), (x, 0.0, z)) for x in (15.0, 18.0, 21.0) for z in [k * 0.2 for k in range(800)]]
    rising = [((3.4, -0.4, z), (3.4, 2.0, z + 0.9), (3.4, 2.0, z)) for z in (20.0, 71.0)]
    monkeypatch.setattr(shore, '_walls', lambda files: list(walls + rising))
    tried = []
    real = shore._side_pieces
    monkeypatch.setattr(shore, '_side_pieces', lambda e, tri, top: tried.append(1) or real(e, tri, top))
    got = run_plan(rows, scene('big', tops=[('soil05_com', (0, 0))]), land_of(rows, 'soil05_com'), lift=[((3, 20), 0.4), ((3, 71), 0.4)])
    made = [e for e in got['edges'] if e['source'] == 'made']
    assert len(made) > 300, len(made)
    assert any(max(e['tops']) == -0.4 for e in made), 'a face under a rising wall ends at its foot'
    assert len(tried) <= 3 * len(made), (len(tried), len(made))
    monkeypatch.setattr(shore, '_walls_beside', lambda index, e: walls + rising)      # the answer of trying every wall
    every = run_plan(rows, scene('big', tops=[('soil05_com', (0, 0))]), land_of(rows, 'soil05_com'), lift=[((3, 20), 0.4), ((3, 71), 0.4)])
    assert [(e['a'], e['b'], e['source'], e['tops']) for e in every['edges']] == [(e['a'], e['b'], e['source'], e['tops']) for e in got['edges']]


def test_a_face_reads_the_ground_at_its_line_from_the_triangles_of_that_place_only(monkeypatch):
    """Setup's water step: every shore edge read every flat ground triangle of the map for the one under it (Route 23: tens of thousands)."""
    rows = ['........................'] * 2 + ['....WWWWWWWW............'] * 150 + ['........................'] * 8

    def quad(x, z, y):
        a, b, c, d = (x, y, z), (x, y, z + 1.0), (x + 1.0, y, z + 1.0), (x + 1.0, y, z)
        return [(a, b, c), (a, c, d)]
    ground = [('grass01_com|g' if (x + z) % 2 else SOIL, t) for x in range(24) for z in range(160) for t in quad(x - 0.5, z - 0.5, 0.0)]
    ground += [('road01_com|r', t) for z in range(20, 40) for t in quad(2.5, z - 0.5, 0.1)]      # a higher sheet on the land: the highest wins
    monkeypatch.setattr(shore, '_grounds', lambda files: iter(ground))
    read = []
    real = shore._height_on
    monkeypatch.setattr(shore, '_height_on', lambda t, x, z: read.append(1) or real(t, x, z))
    args = lambda: (rows, scene('g', tops=[('soil05_com', (0, 0))]), land_of(rows, 'soil05_com'))
    got = run_plan(*args())
    assert len(got['edges']) > 300 and len(read) <= 12 * len(got['edges']), (len(read), len(got['edges']))
    assert {e['ground'] for e in got['edges']} >= {'road01_com|r', SOIL}

    class All(dict):
        def get(self, key, default=None):
            return ground
    monkeypatch.setattr(shore, '_ground_cells', lambda grounds: All())
    every = run_plan(*args())
    assert [(e['a'], e['b'], e['ground']) for e in every['edges']] == [(e['a'], e['b'], e['ground']) for e in got['edges']]
