"""All piers by one rule, 3b: a deck's level is set from its joins, not read from a model's bridge: flat from one land join, a straight tilt between
two, one level across a map border. Made-up maps."""
import deck
import deck_level

WATER, LAWN, PLANK = 0x12B, 0x008, 0x1C5


def made(rows, **more):
    keys = {'~': (WATER, 'W'), '.': (LAWN, '.'), 'p': (PLANK, '.')}
    return dict(id='a', tiles=[''.join(keys[c][1] for c in row) for row in rows], cells=[keys[c][0] for row in rows for c in row],
                behaviors=[0] * sum(map(len, rows)), tilesets=['primary/general'], **more)


def test_one_land_join_gives_a_flat_deck():
    fm = made(['~~~~~~', '.pppp~', '~~~~~~'])
    got = deck.levels(fm, lambda x, z: 0.8 if x == 0 else -0.3)
    assert [round(got[(x, 1)], 3) for x in range(1, 5)] == [0.8] * 4


def test_two_joins_give_a_straight_tilt():
    fm = made(['~' * 32, '.' + 'p' * 30 + '.', '~' * 32])
    got = deck.levels(fm, lambda x, z: 0.8 if x == 0 else -0.16)
    ys = [got[(x, 1)] for x in range(1, 31)]
    assert abs(ys[0] - 0.8) < 0.001 and abs(ys[-1] + 0.16) < 0.001
    assert all(0 < a - b < 0.04 for a, b in zip(ys, ys[1:])), ys


def test_the_grid_is_written_sample_for_sample():
    fm = made(['~~~', '.p~', '~~~'])
    grid = [[0.5 if i // 2 == 0 else 0.1 for i in range(6)] for _ in range(6)]
    got = deck.set_levels(fm, 2, grid)
    assert sorted(got) == [(2, 2), (2, 3), (3, 2), (3, 3)] and set(got.values()) == {0.5}
    assert grid[2][2] == 0.5 and grid[2][4] == 0.1


def test_a_map_made_later_holds_the_earlier_maps_level_at_the_border():
    north = made(['~p~', '~p~'], connections=[dict(direction='down', map='b', offset=0)])
    south = dict(made(['~p~', '~p~'], connections=[dict(direction='up', map='a', offset=0)]), id='b')
    maps = dict(a=north, b=south)
    grid = [[0.4] * 6 for _ in range(4)]
    drawn = deck.set_levels(north, 2, grid)
    earlier = dict(a=dict(deck_edge=deck_level.deck_edge(north, 2, drawn)))
    held = deck_level.deck_held(south, 2, deck.cells(south), maps, earlier)
    assert held == {(1, 0): 0.4}
    grid = [[-0.2] * 6 for _ in range(4)]
    deck.set_levels(south, 2, grid, held)
    assert grid[0][2] == grid[3][3] == 0.4
