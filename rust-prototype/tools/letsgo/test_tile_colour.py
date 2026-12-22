"""furn-made-by-rule (owner pick 12-21 16:29): a piece made by rule takes FireRed's own colour, the mean of the metatile picture on its cell. A made-up tileset (no game files)."""
import json
import os
import struct
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402
import tile_colour as T  # noqa: E402
from PIL import Image  # noqa: E402


def tileset(proto, name, pixels, palette, metatiles, palno=0):
    """`pixels`: {tile number: palette index its 8x8 is filled with}; `palette`: [(r, g, b)] of palette 00; `metatiles`: [[8 (tile, palette) pairs]]."""
    d = os.path.join(proto, "reference", "pokefirered", "data", "tilesets", *name.split("/"))
    os.makedirs(os.path.join(d, "palettes"))
    img = Image.new("P", (128, 128), 0)
    img.putpalette([c for rgb in palette + [(0, 0, 0)] * (256 - len(palette)) for c in rgb])
    for tile, idx in pixels.items():
        ox, oy = (tile % 16) * 8, (tile // 16) * 8
        for y in range(8):
            for x in range(8):
                img.putpixel((ox + x, oy + y), idx)
    img.save(os.path.join(d, "tiles.png"))
    with open(os.path.join(d, "palettes", "%02d.pal" % palno), "w") as f:
        f.write("JASC-PAL\r\n0100\r\n16\r\n" + "".join("%d %d %d\r\n" % c for c in palette + [(0, 0, 0)] * (16 - len(palette))))
    with open(os.path.join(d, "metatiles.bin"), "wb") as f:
        for m in metatiles:
            f.write(struct.pack("<8H", *[(pal << 12) | tile for tile, pal in m]))


def made_up(proto):
    tileset(proto, "primary/p", {0: 0}, [(0, 0, 0)], [[(0, 0)] * 8])
    tileset(proto, "secondary/s", {1: 1}, [(0, 0, 0), (200, 100, 50)], [[(1 + 640, 7)] * 8], palno=7)
    return ["primary/p", "secondary/s"]


def colour_of_glb(path):
    data = open(path, "rb").read()
    j = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
    return [m["pbrMetallicRoughness"]["baseColorFactor"][:3] for m in j["materials"]]


def test_a_metatiles_colour_is_the_mean_of_its_drawn_pixels():
    with tempfile.TemporaryDirectory() as proto:
        sets = made_up(proto)
        got = T.metatile_rgb(proto, sets, 640)          # the secondary tileset's first metatile
        assert got is not None and all(abs(a - b) < 0.01 for a, b in zip(got, (200 / 255, 100 / 255, 50 / 255))), got
        assert T.metatile_rgb(proto, sets, 0) is None, "a picture of nothing but clear pixels has no colour"


def test_a_made_piece_takes_the_colour_of_its_cells_tile_and_not_its_own_palette():
    with tempfile.TemporaryDirectory() as proto, tempfile.TemporaryDirectory() as out:
        sets = made_up(proto)
        fr = {"tiles": ["..", ".."], "cells": [640, 0, 640, 0], "tilesets": sets}
        tint = R.cell_tone(proto, fr, [[0, 0]])
        assert tint is not None and abs(tint[0] - 200 / 255) < 0.01
        plain, tinted = os.path.join(out, "plain.glb"), os.path.join(out, "tinted.glb")
        R.barrel_piece(plain, 1.0, 1.0)
        R.barrel_piece(tinted, 1.0, 1.0, colour=tint)
        base = colour_of_glb(tinted)[0]
        assert all(abs(a - b) < 0.02 for a, b in zip(base, tint)), (base, tint)
        assert base != colour_of_glb(plain)[0], "the maker's own palette is only the fallback"
        other = os.path.join(out, "other.glb")
        R.barrel_piece(other, 1.0, 1.0, colour=R.cell_tone(proto, fr, [[1, 0]]))
        assert colour_of_glb(other)[0] == colour_of_glb(plain)[0], "a cell whose tile has no colour falls back to the maker's palette"


def test_every_colour_taking_maker_is_given_the_tile_colour_by_the_importer():
    src = open(os.path.join(HERE, "import_letsgo_rooms.py"), encoding="utf-8").read()
    assert "tint = cell_tone(proto, world.get(name)" in src and "colour_of=(lambda cells: cell_tone(proto, fr, cells))" in src
    for how in R.COLOURED:
        maker = {"machine": R.machine_piece, "statue": R.statue_piece, "firstaid": R.firstaid_piece, "barrel": R.barrel_piece, "crate": R.crate_piece,
                 "block": R.block_piece, "elevator": R.elevator_door_piece, "pc": R.pc_piece, "table": R.table_piece, "fridge": R.fridge_piece, "panel": R.panel_piece,
                 "pillar": R.pillar_piece, "vent": R.vent_piece, "cable": R.cable_piece, "escalator_up": R.escalator_up_piece, "escalator_down": R.escalator_down_piece,
                 "counter": R.counter_piece, "monitor": R.monitor_piece, "stairs_up": R.stairs_up_piece}[how]
        assert "colour" in maker.__code__.co_varnames[:maker.__code__.co_argcount], how
