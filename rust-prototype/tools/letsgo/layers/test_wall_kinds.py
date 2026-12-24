"""wall_kinds.border: FireRed's border block of a place, four letters by kind."""
import wall_kinds


def attributes(water):
    """A tileset's attribute words by metatile: terrain 2 (bits 9-13) on the metatiles in `water`."""
    return {'primary/general': [(2 << 9) if m in water else 0 for m in range(640)], 'secondary/x': [0] * 384}


def test_a_place_s_border_block_is_named_by_kind():
    place = dict(border=[28, 29, 20, 21], tilesets=['primary/general', 'secondary/x'], tree_metatiles=[20, 21, 28, 29], stone_metatiles=[113], cells=[1])
    assert wall_kinds.border(place, attributes(())) == 'tttt'
    assert wall_kinds.border(dict(place, border=[473] * 4), attributes((473,))) == '~~~~'
    assert wall_kinds.border(dict(place, border=[113] * 4), attributes(())) == 'rrrr'      # in the stone list, used nowhere in the map
    assert wall_kinds.border(dict(place, border=[28, 7, 473, 113]), attributes((473,))) == 't.~r'
    assert wall_kinds.border(dict(place, border=[]), attributes(())) is None
