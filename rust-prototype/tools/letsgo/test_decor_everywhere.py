"""Houses Let's Go draws that no entry takes (OB-6, OB-8). Made-up maps and parts, no game files.
- the decor rule runs on every outdoor map (the list of maps is gone);
- a long cluster (a colonnade lining a path) is judged by the cells its standing triangles cover, not by its box: the path between its columns is not a cell it stands on, and
  water under a column still refuses it;
- a cluster that is left out names why it is (the cells it stands on)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import world_fit  # noqa: E402


def map_of(rows):
    w = len(rows[0])
    return dict(id='m', tiles=rows, cells=[0] * (w * len(rows)), behaviors=[0] * (w * len(rows)), warps=[], connections=[], props=[])


def column(key, x, z0):
    """A post 1 x 1 cell standing at x on rows z0..z0+1, as one triangle pair at walking height."""
    tris = [('wall', ((x - .4, 0.0, z0), (x + .4, 0.0, z0), (x + .4, 1.0, z0 + 1))), ('wall', ((x - .4, 0.0, z0), (x + .4, 1.0, z0 + 1), (x - .4, 1.0, z0 + 1)))]
    return dict(key=key, kind='building', bbox=(x - .4, x + .4, z0, z0 + 1), path='n/col', tris=tris, centre=(x, z0 + .5))


def test_the_decor_rule_runs_on_every_outdoor_map():
    assert area_rules.decor_on(False) and not area_rules.decor_on(True)


def colonnade(rows_blocked):
    """Columns on x 0 and x 12, rows 0..11, joined into one cluster by a lintel over the top; the path between them (x 1..11) is walked."""
    parts = [column((i, 0), x, z) for i, (x, z) in enumerate([(0, z) for z in range(0, 12, 1)] + [(12, z) for z in range(0, 12, 1)])]
    for p in parts:
        p['bbox'] = (p['bbox'][0], p['bbox'][1], p['bbox'][2], p['bbox'][3] + 0.05)      # touching, so building_clusters joins them by the boxes' gap
    tiles = []
    for z in range(14):
        row = ['.'] * 14
        if z in rows_blocked:
            pass
        row[0] = 'X'
        row[12] = 'X'
        tiles.append(''.join(row))
    return parts, tiles


def test_a_long_cluster_is_judged_by_the_cells_it_stands_on():
    parts, tiles = colonnade(())
    # one cluster only when joined: make the lintel part that touches both rows' boxes
    lintel = dict(key=(99, 0), kind='building', bbox=(0.0, 12.0, 0.0, 0.2), path='n/lintel', tris=[], centre=(6.0, 0.1))
    parts.append(lintel)
    fm = map_of(tiles)
    gone = {p['key'] for p in parts}
    stay, follow = area_rules.decor_houses(parts, fm, gone, set(), [], [], set(), set())
    assert stay == gone and not follow, 'the columns stand on blocked cells; the walked path between them is no cell it stands on'


def test_a_column_over_a_cell_one_walks_on_refuses_the_cluster_and_the_reason_is_named():
    parts, tiles = colonnade(())
    parts.append(dict(key=(99, 0), kind='building', bbox=(0.0, 12.0, 0.0, 0.2), path='n/lintel', tris=[], centre=(6.0, 0.1)))
    tiles[5] = '.' + tiles[5][1:]      # the cell under a column is walked
    fm = map_of(tiles)
    why = []
    stay, follow = area_rules.decor_houses(parts, fm, {p['key'] for p in parts}, set(), [], [], set(), set(), why=why)
    assert stay == set() and not follow
    assert why and 'FireRed walks' in why[0][0], why


def test_ob7_the_ivy_of_a_house_that_stays_stays_with_it():
    whole = [dict(box=[0, 4, 0, 4], keys=[(1, 0), (2, 0)])]      # (1, 0) the house, (2, 0) its ivy: a part of another kind under its node
    decor, follow = {(1, 0)}, {}
    area_rules.house_with_its_other_kinds(whole, {(1, 0), (2, 0)}, decor, follow)
    assert decor == {(1, 0), (2, 0)}
    fit = dict(dx=1.0)
    decor, follow = set(), {(1, 0): fit}
    area_rules.house_with_its_other_kinds(whole, {(1, 0), (2, 0)}, decor, follow)
    assert follow == {(1, 0): fit, (2, 0): fit} and not decor, 'it follows the way the house follows'


def test_ob8_a_building_that_goes_is_named_with_its_parts_and_why():
    whole = [dict(box=[0, 4, 0, 4], keys=[(1, 0), (2, 0)]), dict(box=[10, 14, 0, 4], keys=[(3, 0)])]
    parts = [dict(key=(1, 0), tris=[1, 2, 3]), dict(key=(2, 0), tris=[4]), dict(key=(3, 0), tris=[5, 6])]
    why = [('stands on cells FireRed walks or leaves open, e.g. [(1, 1)]; 0 building(s) touched', 2, [0.0, 4.0, 0.0, 4.0])]
    got = area_rules.buildings_left_out(whole, {(1, 0), (2, 0)}, parts, why, 8.0)
    assert got == [dict(box=[0, 4, 0, 4], parts=2, triangles=4, why=why[0][0])], 'the house (3, 0) is not in gone: it stays, it is not named'
    got = area_rules.buildings_left_out(whole, {(3, 0)}, parts, [], 8.0)
    assert got[0]['why'] == 'no entry within 8' and got[0]['triangles'] == 2


def test_one_long_triangle_across_a_walked_cell_between_the_columns_refuses_the_cluster_and_names_that_cell():
    """A triangle more than 8 cells long (a floor slab or a long wall) lies across the path between two columns: it is measured by the cells it covers, not by ten points
    of it (which miss cell (5, 5) here), so the one walked cell it covers is named."""
    parts, tiles = colonnade(())
    parts.append(dict(key=(99, 0), kind='building', bbox=(0.0, 12.0, 4.0, 8.0), path='n/slab', centre=(6.0, 6.0),
                      tris=[('slab', ((0.0, 0.5, 4.0), (12.0, 0.5, 4.0), (12.0, 0.5, 8.0)))]))
    tiles = ['X' * len(r) for r in tiles]      # everything is blocked but the one walked cell
    tiles[5] = tiles[5][:5] + '.' + tiles[5][6:]
    cells = area_rules.standing_cells(parts, (0.0, 12.0, 0.0, 12.0))
    assert (5, 5) in cells, f'the long triangle covers the cell it crosses: {cells}'
    fm = map_of(tiles)
    why = []
    stay, follow = area_rules.decor_houses(parts, fm, {p['key'] for p in parts}, set(), [], [], set(), set(), why=why)
    assert stay == set() and not follow
    assert why and 'FireRed walks' in why[0][0] and '(5, 5)' in why[0][0], why


def canopy(x0=0.0, x1=12.0, z0=4.0, z1=7.0):
    """A long canopy: a rail on the ground (lower than the band the measure samples) and a roof above head height; no triangle stands in the band between,
    so by the placement's measure it stands on no cell (Route 23's two long clusters: 0 cells by half, 20 and 26 blocked cells touched)."""
    key = (0, 0)
    tris = [('rail', ((x0, 0.0, z0), (x1, 0.0, z0), (x1, 0.1, z0))), ('roof', ((x0, 2.0, z0), (x1, 2.0, z0), (x1, 2.0, z1)))]
    return [dict(key=key, kind='building', bbox=(x0, x1, z0, z1), path='n/canopy', tris=tris, centre=((x0 + x1) / 2, (z0 + z1) / 2))]


def test_a_long_cluster_that_stands_on_no_cell_by_the_measure_stays_where_it_is():
    """Route 23's colonnades were left out whole ('0 building(s) touched') because an empty set of cells was read as nowhere to stay; it is nothing in the way
    (the importer's SF-5 cuts what stands over a cell one walks on)."""
    parts = canopy()
    assert area_rules.standing_cells(parts, (0.0, 12.0, 4.0, 7.0)) == []
    fm = map_of(['.' * 14] * 10)      # every cell under it is walked
    why = []
    stay, follow = area_rules.decor_houses(parts, fm, {(0, 0)}, set(), [], [], set(), set(), why=why)
    assert stay == {(0, 0)} and not follow and not why, (stay, why)


def test_a_long_cluster_that_stands_on_no_cell_and_lies_outside_the_map_does_not_stay():
    parts = canopy(x0=20.0, x1=32.0)
    stay, follow = area_rules.decor_houses(parts, map_of(['.' * 14] * 10), {(0, 0)}, set(), [], [], set(), set())
    assert stay == set()


def _reference_standing_cells(cl, box):
    """OB-6 as it was before the batch: every triangle's samples one by one (world_fit.low_samples)."""
    ys = [v[1] for p in cl for _, tri in (p.get('tris') or ()) for v in tri]
    if not ys:
        return area_rules.footprint_cells(box)
    low = min(ys)
    seen = set()
    for p in cl:
        for _, tri in (p.get('tris') or ()):
            seen |= world_fit.low_samples(tri, low)
    count = {}
    for sx, sz in seen:
        c = (sx // world_fit.SUB, sz // world_fit.SUB)
        count[c] = count.get(c, 0) + 1
    return sorted(c for c, n in count.items() if n >= world_fit.SUB ** 2 / 2)


def test_standing_cells_in_one_batch_gives_the_cells_the_triangle_by_triangle_reading_gave(monkeypatch):
    """import-clock-131: the same cells on a made-up long cluster (columns, a low wall, a triangle many cells long, a crown over head height, a floor sliver, a thin slanted
    one), read in one batch; low_samples one by one is no longer called."""
    import random
    rnd = random.Random(7)
    tris = []
    for k in range(12):                                  # columns
        x = 1.0 + k * 0.9
        tris += [((x, 0.0, 2.0), (x + 0.3, 0.0, 2.0), (x + 0.3, 1.2, 2.3)), ((x, 0.0, 2.0), (x + 0.3, 1.2, 2.3), (x, 1.2, 2.3))]
    tris.append(((0.0, 0.0, 5.0), (11.0, 0.9, 5.2), (11.0, 0.3, 6.5)))             # many cells long
    tris.append(((2.0, 3.0, 2.0), (4.0, 3.2, 2.0), (3.0, 3.4, 3.0)))               # a crown over head
    tris.append(((2.0, 0.0, 8.0), (4.0, 0.0, 8.0), (3.0, 0.1, 9.0)))               # on the floor: under HIGH
    for _ in range(30):
        x, z = rnd.uniform(0, 10), rnd.uniform(0, 10)
        tris.append(((x, rnd.uniform(0, 1.4), z), (x + rnd.uniform(-1, 1), rnd.uniform(0, 1.4), z + rnd.uniform(-1, 1)), (x + rnd.uniform(-1, 1), rnd.uniform(0, 1.4), z + rnd.uniform(-1, 1))))
    cl = [dict(tris=[('m', t) for t in tris[:20]]), dict(tris=[('m', t) for t in tris[20:]])]
    box = (0.0, 12.0, 0.0, 12.0)
    want = _reference_standing_cells(cl, box)
    assert want, 'the made-up cluster stands on some cells'
    monkeypatch.setattr(world_fit, 'low_samples', lambda *a, **k: (_ for _ in ()).throw(AssertionError('one triangle at a time')))
    assert area_rules.standing_cells(cl, box) == want
