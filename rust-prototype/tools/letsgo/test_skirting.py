"""FireRed's skirting at the foot of its walls (the Trainer Tower's orange) is a band of that colour in the room, where Let's Go's wall has none
of its own there. Made-up pictures; no game files."""
import import_letsgo_rooms as R
import tile_colour as T

BLUE, ORANGE, LIGHT, SHADE, GREY = (120, 152, 176), (216, 128, 72), (232, 192, 112), (80, 80, 104), (128, 128, 128)


def tile(*runs):
    return [[c] * 16 for c, n in runs for _ in range(n)]


def test_the_stripe_over_the_shadow_is_the_skirting():
    got = T.skirting(tile((BLUE, 9), (LIGHT, 1), (ORANGE, 3), (SHADE, 2), (GREY, 1)))
    assert got == [round((232 + 3 * 216) / 4 / 255, 4), round((192 + 3 * 128) / 4 / 255, 4), round((112 + 3 * 72) / 4 / 255, 4), 4], got


def test_a_line_of_the_walls_own_colour_inside_the_band_is_the_bands():
    got = T.skirting(tile((BLUE, 8), (LIGHT, 1), (BLUE, 1), (ORANGE, 3), (SHADE, 3)))
    assert got[3] == 5, got


def test_a_plain_wall_a_striped_one_and_a_pattern_have_none():
    assert T.skirting(tile((BLUE, 13), (SHADE, 2), (GREY, 1))) is None
    assert T.skirting([[BLUE if x % 4 else ORANGE for x in range(16)] for _ in range(16)]) is None
    assert T.skirting([[BLUE if (x // 2 + y // 2) % 2 else ORANGE for x in range(16)] for y in range(16)]) is None


def test_firereds_band_goes_under_a_wall_with_none_at_its_foot():
    band = {"texture": "letsgo/rooms/made_skirting_d88048.png", "cells": 1.0, "share": 0.0, "band": [0.0, 0.25], "post": 0}
    assert R.with_skirting(None, band) == [band]
    high = {"texture": "cornice", "band": [2.0, 2.3]}
    assert R.with_skirting([high], band) == [band, high]
    own = {"texture": "wainscot", "band": [0.0, 1.6]}
    assert R.with_skirting([own], band) == [own], "Let's Go's own stays"
    assert R.with_skirting([own], None) == [own] and R.with_skirting(None, None) is None
