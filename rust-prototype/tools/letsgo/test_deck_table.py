"""All piers by one rule (design/DESIGN-PIERS-1222.md 3a): the table lacked the land-side half of every walk along a shore and a platform's middle
row, took in a house front, and could not tell a stone quay from a stone path. Made-up maps."""
import deck

WATER, LAWN, PLANK, FRONT, STONE = 0x12B, 0x008, 0x2F5, 0x2D8, 0x2E1
MISSING = (0x344, 0x346, 0x34B, 0x2FB, 0x303, 0x348, 0x349, 0x2F8, 0x2F9, 0x2FA)


def made(rows, secondary):
    """rows: one string a row; `keys` says each letter's (metatile, tile char)."""
    keys = {'~': (WATER, 'W'), '.': (LAWN, '.'), 'p': (PLANK, '.'), 's': (STONE, '.'), 'f': (FRONT, 'X'), 'u': (0x3A0, '.')}
    keys.update({str(i): (n, '.') for i, n in enumerate(MISSING)})
    return dict(id='a', tiles=[''.join(keys[c][1] for c in row) for row in rows], cells=[keys[c][0] for row in rows for c in row],
                behaviors=[0] * sum(map(len, rows)), tilesets=['primary/general', secondary])


def test_the_walk_beside_land_is_deck():
    fm = made(['.......... ..'.replace(' ', ''), '.0123456789.', '~~~~~~~~~~~~'], 'secondary/lavender_town')
    assert deck.cells(fm) == {(x, 1) for x in range(1, 11)}


def test_stone_over_water_is_deck_and_stone_on_land_is_not():
    fm = made(['~~~~~~....', '~sss~~.ss.', '~~~~~~....'], 'secondary/vermilion_city')
    assert deck.cells(fm) == {(1, 1), (2, 1), (3, 1)}


def test_a_house_front_is_no_deck():
    fm = made(['~~~', '~f~', '~~~'], 'secondary/vermilion_city')
    assert not deck.cells(fm)


def test_a_tile_beside_a_deck_that_no_table_holds_is_named():
    fm = made(['~~~~', '~pu.', '~~~~'], 'secondary/lavender_town')
    assert deck.unnamed(fm) == [0x3A0]
