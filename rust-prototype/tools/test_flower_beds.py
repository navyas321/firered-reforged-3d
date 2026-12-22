"""flower-beds: FireRed's flower bed (general metatile 4) is a flower cell, walked like floor, and the flower that stands on it has the bed's colours.
usage: python -m pytest test_flower_beds.py"""
import json
import os
import struct
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / 'letsgo'))
import import_letsgo_kit as kit  # noqa: E402

TOOLS = HERE
GENERAL, BUILDING = 'gTileset_General', 'gTileset_Building'


def world_maker():
    src = (TOOLS / 'import_world.py').read_text(encoding='utf-8')
    ns = {'__file__': str(TOOLS / 'import_world.py'), '__name__': 'import_world_flowers'}
    exec(compile(src[:src.index('def second_layouts')], 'import_world.py', 'exec'), ns)
    return ns


@pytest.fixture(scope='module')
def maker():
    if not (TOOLS.parent / 'reference' / 'pokefirered').exists():
        pytest.skip('needs the pinned decomp (reference/pokefirered)')
    return world_maker()


def test_a_made_up_town_letters_its_walked_bed_and_leaves_its_blocked_one_blocked(maker):
    """The whole step: a made-up layout read by decode_layout. Cells: a walked bed, a blocked bed, plain ground, a path."""
    words = [4, 4 | 1 << 10, 2, 1]
    files = {'block': struct.pack('<4H', *words), 'data/tilesets/primary/general/metatile_attributes.bin': bytes(4 * 640),
             'data/tilesets/secondary/pallet_town/metatile_attributes.bin': bytes(4 * 8)}
    maker['read'] = files.__getitem__
    got = maker['decode_layout'](dict(width=4, height=1, blockdata_filepath='block', primary_tileset=GENERAL, secondary_tileset='gTileset_PalletTown'))
    assert got['tiles'] == ['fX.p']


def test_metatile_four_of_another_tileset_is_no_flower_bed(maker):
    assert maker['tile_letter'](0, 4, BUILDING) == 'p'
    assert maker['tile_letter'](2, 4, GENERAL) == 'g'      # what FireRed's behaviour says comes first


def test_berry_forest_s_flower_clumps_are_flower_cells(maker):
    """outdoor-never-drawn: FireRed's Berry Forest draws its own flower clump, metatile 0x282 of its tile set, on walked cells: the same tile number elsewhere is no flower."""
    words = [0x282, 0x282 | 1 << 10, 4]
    files = {'block': struct.pack('<3H', *words), 'data/tilesets/primary/general/metatile_attributes.bin': bytes(4 * 640),
             'data/tilesets/secondary/berry_forest/metatile_attributes.bin': bytes(4 * 16), 'data/tilesets/secondary/pallet_town/metatile_attributes.bin': bytes(4 * 16)}
    maker['read'] = files.__getitem__
    layout = dict(width=3, height=1, blockdata_filepath='block', primary_tileset=GENERAL)
    assert maker['decode_layout'](dict(layout, secondary_tileset='gTileset_BerryForest'))['tiles'] == ['fXf']
    assert maker['decode_layout'](dict(layout, secondary_tileset='gTileset_PalletTown'))['tiles'] == ['.Xf']


def test_every_real_bed_cell_is_a_flower_cell():
    import game_data
    with open(game_data.data_file('world.json', str(TOOLS.parent)), encoding='utf-8') as f:
        maps = json.load(f)['maps']
    beds = [(m['tiles'][z][x]) for m in maps if not m.get('indoor') and m['tilesets'][0] == 'primary/general'
            for z in range(len(m['tiles'])) for x in range(len(m['tiles'][0])) if m['cells'][z * len(m['tiles'][0]) + x] & 0x3ff == 4]
    assert beds, 'the game data holds no flower bed'
    if 'f' not in beds:
        pytest.skip('this game data was made before the flower letter: make it again with tools/import_world.py')
    assert set(beds) <= {'f', 'X'}


def test_the_petals_take_the_beds_reds_and_the_leaves_stay():
    assert kit.bed_colour(60, 160, 40) == (60, 160, 40)
    assert kit.bed_colour(250, 210, 60) == kit.BED_HEART
    white, orange = kit.bed_colour(245, 245, 245), kit.bed_colour(230, 110, 50)
    assert white == kit.BED_PETAL_LIGHT
    assert orange[0] > 190 and orange[1] < 120 and orange[2] < 100


def test_the_flower_picture_is_recoloured_in_a_copy_with_its_holes_kept(tmp_path):
    from PIL import Image
    src, out = tmp_path / 'tex', tmp_path / 'bed'
    src.mkdir()
    im = Image.new('RGBA', (3, 1))
    im.putdata([(245, 245, 245, 255), (60, 160, 40, 255), (245, 245, 245, 0)])
    im.save(src / 'flower01_com.png')
    (src / 'cloud01.png').write_bytes(b'x')
    kit.bed_textures(str(src), str(out))
    got = list(Image.open(out / 'flower01_com.png').convert('RGBA').getdata())
    assert got[0] == (*kit.BED_PETAL_LIGHT, 255) and got[1] == (60, 160, 40, 255) and got[2][3] == 0
    assert (out / 'cloud01.png').read_bytes() == b'x'
    assert Image.open(src / 'flower01_com.png').convert('RGBA').getpixel((0, 0)) == (245, 245, 245, 255)
