"""CE-3c, SF-9f (BUG-4952e9cf): a bridge and an area's sea go down with what a map's seams did to its ground. Route 12's last rows: the map stands
0.28 up (its offset), Route 13 2.15 down, so WR-7's blend and S-31's easing take Route 12's walk 2.4 down to Route 13's walkway over its last
rows, while its boardwalk (a bridge: CE-3 moves it by the map's offset only) and its sea (SF-9e: up, the sea stays) stayed where they were: RED
walked 1.3 to 1.9 under the deck and under the water. Hand-made maps with the importer's own levelling steps; no game file needed.
usage: python test_seam_bridge_sea.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402
from ledge_rule import sample  # noqa: E402

RES = 4
OFFSET = 0.28          # Route 12's level (S-1)
NEIGHBOUR = -2.15      # Route 13's
DECK = 0.0             # the boardwalk's deck in the model's own frame (Let's Go's: Route 12's and Route 13's models are of one frame)
SEA_TOP = -0.28        # sea_00's waves, in the same frame
ROWS = ['XX..WWWW'] * 16        # a boardwalk (x 2, 3) over the sea, blocked land to its west; Route 13 below the last row


def route12_like():
    """The map, its height map at its level (`level`), the height map the game draws (WR-7's blend down to Route 13 and S-31's easing, as
    import_map makes it) and the residual WR-7 leaves at the seam."""
    fm = {'id': 't', 'tiles': ROWS, 'connections': [{'map': 'n', 'direction': 'down', 'offset': 0}]}
    w, h = len(ROWS[0]), len(ROWS)
    own = lambda x, z: DECK if ROWS[min(max(round(z), 0), h - 1)][min(max(round(x), 0), w - 1)] == '.' else (1.0 if ROWS[0][min(max(round(x), 0), w - 1)] == 'X' else -0.72)  # noqa: E731
    level = [[round(own((i + 0.5) / RES - 0.5, (j + 0.5) / RES - 0.5) + OFFSET, 3) for i in range(w * RES)] for j in range(h * RES)]
    residual = (NEIGHBOUR + DECK) - (OFFSET + DECK)          # the neighbour's walkway at the seam, less this map's: -2.43 at every edge cell
    residuals = [(fm['connections'][0], [(k, residual) for k in range(w)])]
    grid = [row[:] for row in level]
    f.blend_edges(fm, grid, RES, residuals)
    quiet = lambda *_: None      # noqa: E731
    f.level_walkable(fm, grid, RES, log=quiet)
    f.ledge_ground(fm, grid, RES, quiet)
    f.level_walkable(fm, grid, RES, log=quiet)
    f.stairs_slope(fm, grid, RES, quiet)
    return fm, level, grid, residuals


def fields():
    fm, level, grid, residuals = route12_like()
    still = f.without_seams(fm, level, RES)
    seam = [[a - b for a, b in zip(ra, rb)] for ra, rb in zip(grid, still)]
    walk, low = f.seam_fields(fm, seam, RES)
    return fm, grid, residuals, walk, low, seam


def walkway_points():
    """Points of the boardwalk's cells (x 2, 3) at the samples' places and their cells' edges, every row."""
    return [(x / 8.0, z / 8.0) for z in range(-3, 16 * 8 - 4) for x in range(13, 28)]


def test_the_walk_of_route_12s_last_rows_is_under_its_deck_and_its_sea_by_todays_rule():
    _, grid, _, _, _, _ = fields()
    under_deck = max((OFFSET + DECK) - sample(RES, grid, x, z) for x, z in walkway_points())
    under_sea = max((SEA_TOP + f.area_sea_lift(OFFSET)) - sample(RES, grid, x, z) for x, z in walkway_points())
    assert under_deck > 2.0 and under_sea > 1.5, (under_deck, under_sea)


def test_the_bridge_goes_down_with_the_walk_and_stays_the_walk():
    _, grid, _, walk, _, _ = fields()
    assert walk is not None
    off = [(x, z, (OFFSET + DECK + walk(x, z)) - sample(RES, grid, x, z)) for x, z in walkway_points()]
    worst = max(off, key=lambda t: abs(t[2]))
    assert abs(worst[2]) < 0.02, worst
    # at the seam the deck meets the neighbour's walkway (Route 13's own bridge at its level) as the walk does: within a step of the walk (0.25)
    assert abs((OFFSET + DECK + walk(2.5, 15.5)) - (NEIGHBOUR + DECK)) < f.CENTRE_STEP, OFFSET + DECK + walk(2.5, 15.5)
    assert OFFSET + DECK - (NEIGHBOUR + DECK) > 2.0, "today's deck: 2.4 over the neighbour's at the seam"


def test_the_walks_change_is_read_from_the_cells_one_walks_on():
    # the boardwalk's edge (x 1.5: blocked land beside it, which only the blend moves; x 3.5: the sea) goes with the walk's last sample there,
    # not halfway to the change of the cell beside it (the change of every sample read alike would tilt the deck's edge off the walk)
    _, _, _, walk, _, seam = fields()
    mixed = 0.0
    for z in (10.0, 11.0, 12.0, 13.0):
        j = int((z + 0.5) * RES - 0.5)
        for edge, inside in ((1.5, 1.625), (3.5, 3.375)):
            assert abs(walk(edge, z) - walk(inside, z)) < 1e-6, (edge, z, walk(edge, z), walk(inside, z))
        mixed = max(mixed, abs(sample(RES, seam, 1.5, z) - walk(1.5, z)), abs(seam[j][int(1.625 * RES)] - walk(1.5, z)))
    assert mixed > 0.1, 'the land beside the boardwalk was eased less than the walk (the rule has something to choose)'


def test_the_sea_goes_down_under_the_walk_and_meets_the_neighbours_sea_at_the_edge():
    fm, grid, residuals, _, low, _ = fields()

    def sea(x, z):
        return SEA_TOP + f.area_sea_lift(OFFSET, seam=min(f.blend_at(fm, residuals, x, z), low(x, z)))
    # on the boardwalk's cells and the water one cell beside them, the sea stands under the walk
    worst = max(((x, z, sea(x2, z) - sample(RES, grid, x, z)) for x, z in walkway_points() for x2 in (x - 1.0, x, x + 1.0)), key=lambda t: t[2])
    assert worst[2] < -0.2, worst
    # at the edge it is the neighbour's sea (SF-9e: Route 13's went down with its model)
    for x in (2.0, 5.0, 7.5):
        assert abs(sea(x, 15.5) - (SEA_TOP + f.area_sea_lift(NEIGHBOUR))) < 0.01, (x, sea(x, 15.5))
    # where the seams did nothing, SF-9e's rule: up, the sea stays where it was
    assert sea(6.0, 2.0) == SEA_TOP + f.area_sea_lift(OFFSET) == SEA_TOP


def test_a_map_whose_seams_did_nothing_gives_no_field():
    fm, level, _, _ = route12_like()
    still = f.without_seams(fm, level, RES)
    assert f.seam_fields(fm, [[0.0] * len(still[0]) for _ in still], RES) == (None, None)
    assert f.area_sea_lift(-2.15, seam=0.0) == f.area_sea_lift(-2.15) and abs(f.area_sea_lift(0.3, seam=-2.43) + 2.13) < 1e-9
    assert f.area_sea_lift(-2.0, laid=True, seam=-1.0) == 0.0, 'a laid sea (SV-8) keeps its own level'


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print(name, 'ok')
