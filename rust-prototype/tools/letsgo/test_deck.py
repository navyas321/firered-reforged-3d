"""Decks over water (rule D of the design for piers, quays, jetties and plank bridges; step D1): FireRed's own tiles say which cells are deck, not the
water round them, and touching deck cells are one deck. Made-up map: a jetty 3 wide with a blocked rim, a quay 9 wide, a plank bridge between banks
and a sand bar."""
import os

import deck

PLANK, RIM, SIDE, SAND, LAWN, UNKNOWN = 0x1C5, 0x303, 0x1CD, 0x115, 0x008, 0x3FE


def fm():
    w, h = 24, 14
    cells, tiles, behaviours = [LAWN] * (w * h), [['W'] * w for _ in range(h)], [0] * (w * h)

    def put(x, z, metatile, ch='.', behaviour=0):
        cells[z * w + x], tiles[z][x], behaviours[z * w + x] = metatile, ch, behaviour
    for z in range(1, 7):      # the jetty
        put(1, z, RIM, 'X'), put(2, z, PLANK), put(3, z, RIM, 'X')
    for x in range(6, 15):      # the quay, 9 wide: too wide for any guess by the water round it
        for z in (1, 2):
            put(x, z, PLANK)
    for x in range(18, 22):      # the bridge and its side row on the water
        put(x, 4, PLANK)
        put(x, 5, SIDE, 'W')
    for x in range(2, 9):      # the sand bar
        put(x, 10, SAND, '.', 0x21)
    put(12, 10, UNKNOWN)      # a crossing whose tile neither table names: water on both sides
    put(16, 10, LAWN)      # a neck of lawn between two waters: named land, no deck
    return dict(id='a', tiles=[''.join(r) for r in tiles], behaviors=behaviours, cells=cells, tilesets=['primary/general', 'secondary/vermilion_city'])


def test_firered_says_what_is_deck_and_each_run_is_one_deck():
    got = deck.cells(fm())
    assert len(got) == 6 * 3 + 9 * 2 + 4 and (1, 3) in got and (14, 1) in got and (18, 5) not in got and (2, 10) not in got and (12, 10) not in got
    assert sorted(len(r) for r in deck.runs(got)) == [4, 18, 18]


def test_sea_and_bed_lie_under_every_deck_cell_and_under_no_sand_bar():
    under, unnamed = deck.sea_cells(fm())
    assert set(deck.cells(fm())) <= set(under) and not any(z == 10 and x < 9 for x, z in under), 'the sand bar is shore'
    assert (12, 10) in under and unnamed == [(12, 10)], 'a crossing the table does not name keeps its sea, and is said'
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'wet_rules.py'), encoding='utf-8') as f:
        assert 'deck.sea_cells(fm)' in f.read()


def quad(x0, x1, z0, z1, y=0.5):
    q = [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]
    return [(q[0], q[2], q[1]), (q[0], q[3], q[2])]


def test_one_source_per_deck_lets_gos_own_only_when_it_fits():
    """Rule c: Let's Go's deck pieces are a deck's source only when they cover every deck cell, lie nowhere over 0.25 outside the outline and stand within
    0.05 of the walked height; else the deck is made, whole."""
    run = {(x, z) for x in (2, 3) for z in (1, 2, 3)}
    walk = lambda x, z: 0.5
    assert deck.source(run, quad(1.5, 3.5, 0.5, 3.5), walk) == 'model'
    assert deck.source(run, quad(1.3, 3.7, 0.5, 3.5), walk) == 'model', 'a little past the edge'
    assert deck.source(run, quad(1.5, 3.5, 0.5, 2.5), walk) == 'made', 'a cell uncovered'
    assert deck.source(run, quad(1.0, 3.5, 0.5, 3.5), walk) == 'made', 'half a cell off, over the water'
    assert deck.source(run, quad(1.5, 3.5, 0.5, 3.5, y=0.6), walk) == 'made', 'not at the walked height'
    assert deck.source(run, [], walk) == 'made'


def test_no_walked_crossing_over_water_is_left_unnamed():
    """Every walked cell with water on two opposite sides, over the game's maps, is named: a deck by its tile, or land (a neck of lawn or sand, a current)."""
    import register_areas
    under, unnamed = deck.sea_cells(fm())
    assert (16, 10) not in under and unnamed == [(12, 10)]
    left = {}
    for mid, m in register_areas.world().items():
        if not m.get('indoor') and m.get('cells'):
            got = deck.sea_cells(m)[1]
            if got:
                left[mid] = sorted({hex(m['cells'][z * len(m['tiles'][0]) + x] & 0x3FF) for x, z in got})
    assert not left, left


def area(tris):
    return sum(abs((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])) / 2 for a, b, c in tris)


def test_a_models_deck_pieces_are_cut_on_the_outline():
    """Rule c: a deck that is made takes every deck-kind triangle off the cells within one cell of it and off every water cell; what lies farther stays,
    cut exactly on the cells' edges."""
    run = {(2, 1), (2, 2)}
    water = {(x, 6) for x in range(0, 9)}
    zone = deck.zone(run, water)
    assert (1, 0) in zone and (3, 3) in zone and (4, 1) not in zone and (5, 6) in zone
    kept = deck.cut(quad(0.5, 6.5, 0.5, 1.5), zone)      # along row 1, from the cell beside the deck on
    assert abs(area(kept) - 3.0) < 1e-6 and min(v[0] for t in kept for v in t) == 3.5, kept
    assert deck.cut(quad(2.0, 2.4, 1.0, 1.4), zone) == [] and area(deck.cut(quad(5.0, 6.0, 3.0, 4.0), zone)) == area(quad(5.0, 6.0, 3.0, 4.0))


def test_a_standing_thing_goes_or_stays_whole_by_its_foot():
    zone = deck.zone({(2, 2)}, set())
    assert not deck.stays((2.4, 2.0), zone) and deck.stays((6.0, 2.0), zone)


def test_a_made_deck_has_one_top_a_kerb_on_every_open_edge_and_a_side_down_to_the_water():
    """Rule d: a jetty of 2 x 3 cells, land north of it, water round the rest: the top ends on the outline, the kerb stands on every open edge and nowhere
    else, each open edge is closed from the top down, and at the join there is neither."""
    run = {(x, z) for x in (2, 3) for z in (2, 3, 4)}
    wet = lambda x, z: z >= 2 and (x, z) not in run
    got = deck.made(run, lambda x, z: 0.5, wet, bottom=0.2)
    assert len(got['top']) == len(run) and {p[1] for q in got['top'] for p in q} == {0.5}
    assert len(got['side']) == 3 + 3 + 2 == len(got['kerb_edges']), (len(got['side']), got['kerb_edges'])
    assert not any(q[0][2] == q[1][2] == 1.5 for q in got['side']), 'no face at the join with the land'
    assert all(sorted({p[1] for p in q}) == [0.2, 0.5] for q in got['side'])
    assert len(got['kerb']) == len(got['kerb_edges']) * 3 and max(p[1] for q in got['kerb'] for p in q) == 0.5 + deck.KERB_UP
