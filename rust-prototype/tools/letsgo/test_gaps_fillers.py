"""D-716: the gaps report's fillers (tools/world_gaps_report.py `fillers`, the mirror of world_fill.rs `fillers`) give each blocked
cell nothing covers its kind, in the game's order, on FireRed's real world.json (as tools/make_data.ps1 makes it: the folder FR3D_GAME_DATA names,
else data/; skipped without it on a builder's PC, a failure in CI).
usage: python test_gaps_fillers.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
import register_areas  # noqa: E402
import world_gaps_report  # noqa: E402


def maps():
    try:
        return register_areas.world()
    except FileNotFoundError as e:
        if os.environ.get('GITHUB_ACTIONS'):
            raise      # CI makes data/world.json (make_data.ps1) before this runs: missing there is a broken run, never a skip
        try:
            import pytest
            pytest.skip('no FireRed world.json: %s' % e)
        except ImportError:
            print('skipped: no FireRed world.json')
            return None


def kinds(m):
    """{(x, z): kind} of every blocked cell of `m` when nothing covers it and no kit piece stands there; and the cells of no kind."""
    kindless = []
    out = {(x, z): k for x, z, k in world_gaps_report.fillers(m, lambda x, z: 0.0, False, (), False, 3, kindless=kindless)}
    return out, {(x, z): mid for x, z, mid in kindless}


def test_each_blocked_cell_gets_its_kind_in_the_games_order():
    w = maps()
    if w is None:
        return
    # A signpost (MB_SIGNPOST) is a sign: Route 1's (9, 31).
    assert kinds(w['route1'])[0][(9, 31)] == 'sign'
    # A post: the general tileset's 238, the grey post with its chain, is the fence (Route 5 (22, 32)).
    assert kinds(w['route5'])[0][(22, 32)] == 'fence'
    # A wall panel: the Celadon tileset's 736 is the block (Celadon (4, 5)).
    assert kinds(w['celadon'])[0][(4, 5)] == 'stone'
    # FireRed's round bush (general metatile 5) stands on its own cell: Cerulean's (21, 6) and (34, 12).
    cer = kinds(w['cerulean'])[0]
    assert cer[(21, 6)] == 'round_bush' and cer[(34, 12)] == 'round_bush'
    # A tree tile is undergrowth: Route 1's top row.
    r1 = kinds(w['route1'])[0]
    assert [r1[(x, 0)] for x in range(8)] == ['bush'] * 8
    # In a cave every blocked rock cell is the cave's undergrowth, whatever its metatile: Mt. Moon 1F's corner (0, 0), metatile 667.
    assert kinds(w['mt_moon_1f'])[0][(0, 0)] == 'bush'
    # A cell of no kind draws nothing and is listed with its metatile: Pallet Town's house part (5, 4), metatile 649.
    pallet, none = kinds(w['pallet'])
    assert (5, 4) not in pallet and none[(5, 4)] == 649


def test_the_bushes_spill_only_into_cells_one_walks_on():
    """look|outdoor|gaps-left-after-1153, the mirror of world_fill.rs bush_spot: a tree cell's undergrowth moved off a building toward
    a blocked cell keeps its size (Saffron (12, 15), the tree cell (12, 16) below it); toward a cell one walks on its crown spills at
    most SPILL."""
    r = world_gaps_report
    building = [[11.25, 27.25, 9.25, 14.77]]
    x, z, s = r.bush_spot((12, 15), building, False, lambda c: c != (12, 16))
    assert x == 12 and abs(z - 15.3) < 1e-6 and s > 0.9 and z - r.BUSH_REACH * s >= 14.77 - 1e-6
    _, z, s = r.bush_spot((12, 15), building, False, lambda c: True)
    assert s < 0.8 and z + r.BUSH_REACH * s <= 15.5 + r.SPILL + 1e-6
    m = dict(tiles=['XX', 'X.'])
    assert not r.open_side(m, (0, 1)) and r.open_side(m, (1, 1)) and r.open_side(m, (2, 0)) and r.open_side(m, (0, -1))


if __name__ == '__main__':
    test_each_blocked_cell_gets_its_kind_in_the_games_order()
    test_the_bushes_spill_only_into_cells_one_walks_on()
    print('ok')
