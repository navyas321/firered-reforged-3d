"""furn-made-by-rule (owner pick 12-21 16:29): a piece made by rule takes FireRed's own colour, the mean of the metatile picture on its cell. A made-up tileset (no game files).
tile-colour-table: the colours are computed where the decomp is (tools/make_tile_colours.py) and the importer reads tile-colours.json alone; a player's PC has no decomp."""
import json
import os
import pathlib
import struct
import sys
import tempfile

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402
import tile_colour as T  # noqa: E402
from PIL import Image  # noqa: E402

PROTO = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(PROTO / 'tools'))
import make_tile_colours as maker  # noqa: E402

DECOMP = PROTO / 'reference' / 'pokefirered'


def pictures(proto, sets):
    """The maker's reader over the made-up tilesets (their files named as headers.h would name them)."""
    got = maker.Pictures.__new__(maker.Pictures)
    base = os.path.join(proto, "reference", "pokefirered", "data", "tilesets")
    got.folders = {n: (os.path.join(base, *n.split("/"), "metatiles.bin"), os.path.join(base, *n.split("/"), "tiles.png"), os.path.join(base, *n.split("/"), "palettes"))
                   for n in sets}
    got.cache = {}
    return got


def table_beside(proto, sets):
    """tile-colours.json as the maker writes it from the made-up tilesets."""
    made = pictures(proto, sets)
    rows = {"|".join(sets): {str(mid): list(made.rgb(sets, mid)) if made.rgb(sets, mid) else None for mid in (0, 640)}}
    with open(os.path.join(proto, T.TABLE), "w", encoding="utf-8") as f:
        json.dump(rows, f)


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
        got = pictures(proto, sets).rgb(sets, 640)          # the secondary tileset's first metatile
        assert got is not None and all(abs(a - b) < 0.01 for a, b in zip(got, (200 / 255, 100 / 255, 50 / 255))), got
        assert pictures(proto, sets).rgb(sets, 0) is None, "a picture of nothing but clear pixels has no colour"


def test_a_made_piece_takes_the_colour_of_its_cells_tile_and_not_its_own_palette():
    with tempfile.TemporaryDirectory() as proto, tempfile.TemporaryDirectory() as out:
        sets = made_up(proto)
        fr = {"tiles": ["..", ".."], "cells": [640, 0, 640, 0], "tilesets": sets}
        table_beside(proto, sets)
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
        maker = {"stair_panel": R.stair_panel_piece, "machine": R.machine_piece, "statue": R.statue_piece, "firstaid": R.firstaid_piece, "barrel": R.barrel_piece, "rug": R.rug_piece, "book_table": R.book_table_piece, "crate": R.crate_piece,
                 "block": R.block_piece, "elevator": R.elevator_door_piece, "lift_house": R.lift_house_piece, "pc": R.pc_piece, "table": R.table_piece, "fridge": R.fridge_piece, "panel": R.panel_piece,
                 "pillar": R.pillar_piece, "vent": R.vent_piece, "cable": R.cable_piece, "escalator_up": R.escalator_up_piece, "escalator_down": R.escalator_down_piece,
                 "counter": R.counter_piece, "monitor": R.monitor_piece, "stairs_up": R.stairs_up_piece, "stairs_down": R.stairs_down_piece,
                 "armchair": R.armchair_piece, "settee": R.settee_piece, "lounger": R.lounger_piece, "register": R.register_piece,
                 "stool": R.stool_piece, "telephone": R.telephone_piece, "low_bed": R.low_bed_piece,
                 "plant": R.plant_piece, "shutter": R.shutter_piece, "binoculars": R.binoculars_piece, "rubble": R.rubble_piece, "food": R.food_piece,
                 "sign": R.sign_piece, "rail": R.rail_piece, "console": R.console_piece, "plinth": R.plinth_piece, "table_computer": R.table_computer_piece, "game_box": R.game_box_piece, "rack": R.rack_piece, "crest": R.crest_piece, "stove": R.stove_piece, "lamp_rail": R.lamp_rail_piece, "office_desk": R.office_desk_piece, "cabinet": R.cabinet_piece, "papers": R.papers_piece, "stairs_down": R.stairs_down_piece}[how]
        assert "colour" in maker.__code__.co_varnames[:maker.__code__.co_argcount], how

FR = dict(tiles=['...'], tilesets=['primary/building', 'secondary/silph_co'], cells=[5, 0x280 + 3, 999])


def with_table(tmp_path, rows):
    (tmp_path / T.TABLE).write_text(json.dumps(rows), encoding='utf-8')
    return str(tmp_path)


def test_a_made_piece_takes_its_colour_with_no_decomp_there(tmp_path, capsys):
    proto = with_table(tmp_path, {'primary/building|secondary/silph_co': {'5': [0.5, 0.25, 0.125], str(0x280 + 3): None}})
    assert not (tmp_path / 'reference').exists()
    colour = R.cell_tone(proto, FR, [(0, 0)])
    assert colour == (0.5, 0.25, 0.125)
    assert R.tone(colour, (1, 1, 1, 1)) == (0.5, 0.25, 0.125, 1.0)
    assert R.cell_tone(proto, FR, [(1, 0)]) is None, 'a picture all clear'
    assert capsys.readouterr().out == ''
    assert R.cell_tone(proto, FR, [(2, 0)]) is None and R.cell_tone(proto, FR, [(2, 0)]) is None, 'a metatile the table lacks: the default, never a stop'
    assert capsys.readouterr().out.count('no FireRed colour for metatile 999') == 1, 'one line'


def test_with_no_table_at_all_the_pieces_keep_their_own_colours(tmp_path, capsys):
    assert R.cell_tone(str(tmp_path), FR, [(0, 0)]) is None
    assert 'tile-colours.json cannot be read' in capsys.readouterr().out


decomp = pytest.mark.skipif(not (DECOMP / 'src' / 'data' / 'tilesets' / 'headers.h').is_file(), reason='no decomp here')


@decomp
def test_silph_co_is_coloured_from_condominiums_pictures_and_palettes():
    folders = maker.tileset_folders(str(DECOMP))
    meta, tiles, palettes = folders['secondary/silph_co']
    assert os.path.normpath(meta).endswith(os.path.join('silph_co', 'metatiles.bin'))
    assert os.path.normpath(tiles).endswith(os.path.join('condominiums', 'tiles.png')), tiles
    assert os.path.normpath(palettes).endswith(os.path.join('condominiums', 'palettes')), palettes
    pictures = maker.Pictures(str(DECOMP))
    silph = pictures.rgb(['primary/building', 'secondary/silph_co'], 0x280 + 3)
    # the same eight tiles drawn as Condominiums draws them: its pictures and its palettes
    entries = pictures.entries('secondary/silph_co')[3]
    pictures.cache[('meta', 'secondary/condominiums')] = [()] * 3 + [entries]
    assert silph is not None and silph == pictures.rgb(['primary/building', 'secondary/condominiums'], 0x280 + 3)


@decomp
def test_the_committed_table_is_what_the_decomp_gives_for_every_cell_of_the_indoor_maps():
    import game_data
    world = json.loads(pathlib.Path(game_data.data_file('world.json', str(PROTO))).read_text(encoding='utf-8'))
    committed = json.loads((PROTO / T.TABLE).read_text(encoding='utf-8'))
    made = maker.table(str(DECOMP), maker.maps_with_rooms(world))
    maker.add_kerbs(made, str(DECOMP), world['maps'])
    made['foot'] = maker.feet(str(DECOMP), maker.maps_with_rooms(world))
    lost = {k: sorted(set(made[k]) - set(committed.get(k, {})))[:5] for k in made if set(made[k]) - set(committed.get(k, {}))}
    assert not lost, f'run tools/make_tile_colours.py: cells with no colour in the table: {lost}'
    assert {k: {m: committed[k][m] for m in made[k]} for k in made} == made
