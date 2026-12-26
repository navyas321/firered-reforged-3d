"""One body of rock: FireRed's south-wall tiles are told from its north-rim tiles by where the walks and the water lie beside them."""
import wall_kinds
from test_wall_kinds import rock_place


def test_a_south_wall_tile_is_told_from_a_north_rim_tile():
    # tile 115 has a walk south of it only, tile 116 north of it only
    south = rock_place(['X' * 30, '.' * 30], {(x, 0): 115 for x in range(30)})
    north = rock_place(['.' * 30, 'X' * 30], {(x, 1): 116 for x in range(30)})
    found = wall_kinds.south_walls([south, north])
    assert found == {('primary/general', 115)}
    assert wall_kinds.south_rows(south, ['#' * 30, '.' * 30], found) == ['S' * 30, ' ' * 30]
