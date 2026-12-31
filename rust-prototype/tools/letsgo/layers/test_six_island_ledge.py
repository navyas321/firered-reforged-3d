"""A Center's and a Mart's own tiles are a building's, whatever FireRed's list of stone says (BUG-5e1a7c73): SIX ISLAND's Mart is four cells
wide and Let's Go's covers three; the fourth, taken for rock, stood as two square brown rims round bare lawn."""
import wall_kinds


def test_a_mart_s_own_tiles_are_a_building_though_the_list_of_stone_holds_them():
    place = {'cells': [0x38 | 1 << 10, 0x40 | 1 << 10, 0x32 | 1 << 10, 0x281 | 1 << 10], 'behaviors': [0, 0, 0, 0],
             'tilesets': ['primary/general', 'secondary/sevii_islands_45'], 'stone_metatiles': [0x38, 0x40, 0x32, 0x281]}
    assert wall_kinds.of(place, ['####']) == ['hhhr']
