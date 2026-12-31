"""BUG-5e1a7c34: MT. EMBER SPA's walk is FireRed's pale sand (MB_SAND_CAVE, its own speckled tiles), laid as the cave floor's brown."""
from world import added_cells

SPA = ('primary/general', 'secondary/mt_ember')


def test_the_spa_s_speckled_sand_is_the_pale_ground():
    for tile in (0x320, 0x322, 0x32C, 0x32D):
        place = {'tilesets': list(SPA), 'behaviors': [0x2B, 0x2B], 'cells': [tile, tile]}
        zone = {'kind': 'cave', 'width': 2, 'height': 1}
        assert added_cells._ground(place, zone, 0, 0) == 'pale', hex(tile)
