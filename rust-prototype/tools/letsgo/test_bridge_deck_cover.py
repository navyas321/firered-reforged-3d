"""CE-3b: a bridge's deck over a cell FireRed blocks covers it whatever ground lies under the deck, as the bridge's rails do (CE-3).
Route 24's Nugget Bridge (BUG-3f7749a1): Let's Go's deck is wider than FireRed's walk and lies over FireRed's east railing (13, 17..39, metatiles
0x2CF/0x2EF), with Let's Go's own rail standing in the cell beside it. Over the river the deck stood more than a quarter tile over the ground under it
and counted; at the south end the ground the import gives the samples under the deck (Let's Go draws none there) climbs to within 0.04 to 0.2
of it, so the railing cells (13, 32..39) counted as bare:
SF-6 stood a rock and D-260 the game's stone block on each, a row of raised blocks on the deck. Hand-made maps and parts: no game file is read,
except by the last test (FIRERED_LETSGO_ROMFS, else skipped)."""
import os
import sys
import tempfile

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402
import wall_faces  # noqa: E402
import world_fit  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
DECK = 0.98


def quad(x0, x1, z0, z1, y):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    return [(a, b, c), (a, c, d)]


def bridge_map():
    """A bridge north to south, 8 rows: FireRed's railings (X) at x 1 and x 5, its walk at x 2-4, water west, land east (x 6)."""
    return dict(id='t', tiles=['WX...X.'] * 8, connections=[], behaviors=[0] * 56)


# Let's Go's bridge, wider than FireRed's walk on the east: its deck spans x 1.5..5.5 (over FireRed's east railing, cell 5), a piece a row as
# Let's Go's deck is cut, and its east rail stands at x 5.5..6.25, in the cell beside it (6).
DECK_TRIS = [t for z in range(8) for t in quad(1.5, 5.5, z - 0.5, z + 0.5, DECK)]
RAIL_TRIS = [((5.5, DECK, z), (6.25, DECK + 1.2, z), (6.25, DECK + 1.2, z + 1.0)) for z in (-0.5, 0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5)]


def river_then_bank(x, z):
    """The ground under the bridge: the river a tile under the deck in rows 0-3, then the bank, risen to 0.05 under the deck, in rows 4-7
    (the rails' rule counts a deck piece by its box, so row 3's piece, over the river, also covers row 4)."""
    return DECK - 1.0 if z < 3.5 else DECK - 0.05


def test_the_railing_under_the_deck_is_covered_whatever_ground_lies_under_it():
    fm = bridge_map()
    east = {(5, z) for z in range(8)}
    old = f.bridge_cover(fm, DECK_TRIS + RAIL_TRIS, river_then_bank)
    assert {(5, z) for z in range(4)} <= old and not old & {(5, z) for z in range(5, 8)}, 'the fault: over the bank the deck counted for nothing'
    assert f.deck_cover(fm, DECK_TRIS, river_then_bank) == east
    assert east <= f.bridge_cover(fm, DECK_TRIS + RAIL_TRIS, river_then_bank, decks=DECK_TRIS)


def test_a_covered_railing_shows_its_sides_so_no_filler_stands_on_it():
    # D-260 reads the same cells (wall_faces.map_samples hands the deck to bridge_cover): no side of the railing under the deck is bare
    fm = bridge_map()
    covered = f.bridge_cover(fm, DECK_TRIS + RAIL_TRIS, river_then_bank, decks=DECK_TRIS)
    bare = wall_faces.bare_cells(fm, wall_faces.whole_cells(set(), covered))
    assert not {c for c in bare if c[0] == 5}
    assert {c for c in wall_faces.bare_cells(fm, wall_faces.whole_cells(set(), f.bridge_cover(fm, DECK_TRIS + RAIL_TRIS, river_then_bank)))
            if c[0] == 5} == {(5, z) for z in range(5, 8)}


def test_only_a_blocked_cell_half_under_the_deck_counts():
    fm = bridge_map()
    narrow = quad(1.5, 4.75, -0.5, 7.5, DECK)            # a deck that reaches a quarter into the railing cell
    assert f.deck_cover(fm, narrow, river_then_bank) == set()
    wide = quad(-0.5, 6.5, -0.5, 7.5, DECK)              # a cell one walks on (x 2..4, x 6) or water (x 0) is never in it
    assert f.deck_cover(fm, wide, river_then_bank) == {(x, z) for x in (1, 5) for z in range(8)}


def test_a_deck_buried_in_the_bank_or_standing_on_edge_covers_nothing():
    fm = bridge_map()
    assert f.deck_cover(fm, DECK_TRIS, lambda x, z: DECK + world_fit.HIGH + 0.05) == set(), 'a deck end that dives under the bank is not drawn there'
    assert f.deck_cover(fm, DECK_TRIS, lambda x, z: DECK + world_fit.HIGH - 0.05) == {(5, z) for z in range(8)}
    upright = [((4.5, 0.0, z), (5.5, 0.0, z), (5.5, 2.0, z)) for z in (0.0, 1.0)]       # the deck's side: it faces sideways, not up
    assert f.deck_cover(fm, upright, river_then_bank) == set()
    assert f.bridge_cover(fm, RAIL_TRIS, river_then_bank, decks=()) == f.bridge_cover(fm, RAIL_TRIS, river_then_bank), 'no deck, the rails alone, as before'


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_nugget_bridges_deck_covers_fireReds_east_railing_at_its_south_end():
    # Route 24's two models as the import reads them (C37: town004_00's half of the bridge takes road024_00's root). Let's Go draws no ground
    # under the bridge; the import's ground there stood 0.04 to 0.2 under the deck at its south end (0.20.2's route24_height.json), so the
    # ground here is the deck's own height less a tenth of a tile.
    import terrain
    import scenery_kinds
    work = tempfile.mkdtemp()
    models = f.Models(ROMFS, work)
    fm = f.world()['route24']
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    rows = f.plan()['route24']
    lead = next(r for r in rows if r['model'] == f.MAPS['route24']['bridge_frame'])
    root = (lead['root'][0], lead['root'][1], f.SCALE)
    decks, rails = [], []
    for r in rows:
        for p in models.aparts(models.get(r['area'], r['model'], root)):
            if p['kind'] == 'bridge':
                for name, tri in p['tris']:
                    (decks if scenery_kinds.is_bridge_deck(name) else rails).append(tri)
    railing = {(13, z) for z in range(17, 40)}       # FireRed's east railing, metatiles 0x2CF/0x2EF
    assert all(fm['tiles'][z][x] == 'X' for x, z in railing)
    shown = f.deck_cover(fm, decks, lambda x, z: -100.0)
    assert railing <= shown and all(x == 13 for x, _ in shown), "Let's Go's deck lies over FireRed's east railing, and over no other blocked cell"
    res, top = 4, {}
    for tri in decks:
        if terrain.tri_normal_y(tri) >= f.DECK_UP:
            for j, i, y in terrain.cover(tri[0], tri[1], tri[2], res, w * res, h * res):
                top[(j, i)] = max(top.get((j, i), -1e9), y)
    close = lambda x, z: top.get((min(int((z + 0.5) * res), h * res - 1), min(int((x + 0.5) * res), w * res - 1)), 0.1) - 0.1
    old = f.bridge_cover(fm, rails + decks, close)
    assert len(railing - old) >= 20, "the fault: with the ground close under the deck the rails' rule leaves the railing bare (Let's Go's rail stands in cell 14)"
    assert railing <= f.bridge_cover(fm, rails + decks, close, decks=decks)
    assert f.bridge_cover(fm, rails + decks, close, decks=decks) - old <= shown, 'the rule adds only cells the deck lies over'
