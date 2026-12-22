"""walls-as-plain-dark-blocks (BUG-7a7a3d19): the wall picture is the one with the most area, unless that is far darker than FireRed's own wall tiles: then the
model's wall-height picture nearest FireRed's colour."""
import os
import tempfile

from PIL import Image

import import_letsgo_rooms as R


def pictures(**colours):
    d = tempfile.mkdtemp()
    for name, rgb in colours.items():
        Image.new("RGB", (8, 8), rgb).save(os.path.join(d, name + ".png"))
    return d


def test_a_wall_far_darker_than_fireds_takes_the_nearest_of_the_models_own():
    d = pictures(dark=(60, 58, 50), pale=(220, 220, 222), green=(70, 120, 90))
    assert R.wall_by_colour({"dark": 6.0, "pale": 3.0, "green": 1.0}, "dark", d, (222, 231, 231)) == "pale"


def test_a_wall_near_enough_to_fireds_stays():
    d = pictures(mid=(150, 130, 110), pale=(220, 220, 222))
    assert R.wall_by_colour({"mid": 6.0, "pale": 3.0}, "mid", d, (212, 155, 123)) == "mid"


def test_a_picture_barely_on_the_wall_is_not_taken():
    d = pictures(dark=(60, 58, 50), pale=(220, 220, 222))
    assert R.wall_by_colour({"dark": 99.0, "pale": 1.0}, "dark", d, (222, 231, 231)) == "dark"


def test_no_fireds_colour_changes_nothing():
    assert R.wall_by_colour({"dark": 1.0}, "dark", pictures(dark=(1, 1, 1)), None) == "dark"


def test_fireds_tone_is_on_the_pictures_scale(monkeypatch):
    monkeypatch.setattr(R, "cell_tone", lambda proto, fr, cells: (1.0, 0.5, 0.0))
    fr = {"tiles": ["XX", ".."], "cells": [1 << 10, 1 << 10, 0, 0]}
    assert R.fr_wall_tone("p", fr, []) == (255.0, 127.5, 0.0)


def test_the_part_the_model_calls_wall_comes_first_when_it_is_light_enough():
    d = pictures(dark=(60, 58, 50), wall=(180, 170, 150), pale=(222, 230, 230))
    assert R.wall_by_colour({"dark": 6.0, "wall": 2.0, "pale": 2.0}, "dark", d, (222, 231, 231), named="wall") == "wall"
    assert R.wall_by_colour({"dark": 6.0, "pale": 2.0}, "dark", d, (222, 231, 231), named="missing") == "pale"


def test_a_dark_brown_panel_stays_and_a_dark_grey_block_goes():
    """The houses keep Let's Go's wooden panelling: only a dark picture with next to no colour is no wall."""
    d = pictures(panel=(79, 69, 56), block=(74, 68, 58), pale=(222, 230, 230))
    want = (222, 231, 231)
    assert R.wall_by_colour({"panel": 6.0, "pale": 3.0}, "panel", d, want) == "panel"
    assert R.wall_by_colour({"block": 6.0, "pale": 3.0}, "block", d, want) == "pale"
