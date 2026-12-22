"""safari-exits-red-sunk: a model's grass card over a walked cell no model has ground under goes; tall grass keeps its cards."""
import gf2glb
import import_letsgo_field as ilf


def test_a_grass_card_over_a_walked_hole_goes_and_one_over_tall_grass_stays():
    """The Safari Zone's exits have no model ground, and a grass card stayed 0.5 up over the game's ground there."""
    fm = dict(id='made_up', tiles=['..g'], connections=[], warps=[], signs=[], props=[], npcs=[], map_type='MAP_TYPE_ROUTE', cells=[0] * 3,
              behaviors=[0] * 3, tilesets=['primary/general', 'primary/general'])
    res = 4
    holes = [[True] * (3 * res) for _ in range(res)]
    for row in holes:
        row[:res] = [False] * res      # the first cell has its model's ground
    squares = ilf.bare_card_squares(fm, [dict(holes=holes)], res)
    covers = lambda x: any(x0 < x < x1 and z0 < 0.1 < z1 for x0, x1, z0, z1 in squares)
    assert not covers(0.1) and covers(1.1) and not covers(2.1)
    place = {0: (0.9, 0.5, 0.0), 1: (1.3, 0.5, 0.0), 2: (1.1, 0.5, 0.2)}
    hung = gf2glb.hung_cards([(0, 1, 2)], ['card'], lambda v: place[v], squares, lambda x, y, z: y > gf2glb.CARD_HANG)
    assert hung == {'card'}
