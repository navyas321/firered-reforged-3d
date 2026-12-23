"""All piers by one rule, 3c and 3d: a wood edge on water is a skirt board on posts, a stone edge a closed wall with a kerb, an edge on land neither."""
import deck

WET = lambda x, z: z != 0      # land north of the deck, water everywhere else
RUN = {(x, 1) for x in range(1, 7)}      # 6 cells along x


def test_a_wood_edge_has_a_skirt_on_posts_and_no_kerb():
    got = deck.made(RUN, lambda x, z: 0.5, WET, bottom=-0.8, stone=set())
    assert not got['kerb'] and not got['kerb_edges']
    assert len(got['side']) == 6 + 1 + 1 and all(sorted({p[1] for p in q}) == [0.25, 0.5] for q in got['side'])
    centres = sorted({(round(sum(p[0] for q in got['posts'][n:n + 4] for p in q) / 16, 1), round(sum(p[2] for q in got['posts'][n:n + 4] for p in q) / 16, 1))
                      for n in range(0, len(got['posts']), 4)})
    assert centres == [(0.6, 0.5), (0.6, 1.4), (1.5, 1.4), (3.5, 1.4), (5.5, 1.4), (6.4, 0.5), (6.4, 1.4)], centres
    assert all(sorted({p[1] for p in q}) == [-0.8, 0.25] for q in got['posts'])


def test_a_stone_edge_is_a_closed_wall_with_a_kerb():
    got = deck.made(RUN, lambda x, z: 0.5, WET, bottom=-0.8, stone=RUN)
    assert not got['posts'] and len(got['kerb']) == 3 * len(got['side']) == 24
    assert all(sorted({p[1] for p in q}) == [-0.8, 0.5] for q in got['side'])
    assert max(p[1] for q in got['kerb'] for p in q) == 0.5 + 0.1


def test_stone_cells_are_the_stone_tiles_of_the_deck():
    fm = dict(tiles=['WWWW', 'W..W', 'WWWW'], cells=[0x12B] * 5 + [0x2E1, 0x308] + [0x12B] * 5, tilesets=['secondary/vermilion_city'])
    assert deck.cells(fm) == {(1, 1), (2, 1)} and deck.stone_cells(fm) == {(1, 1)}
