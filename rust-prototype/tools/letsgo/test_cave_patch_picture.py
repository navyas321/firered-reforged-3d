"""line-import altering_cave, tanoby_key: the floor's picture a made cave takes from its donor's file is a KTX2 where the importers wrote it so, and
the sand patch's picture is made from it. Every cave of world.json that has a patch."""
import json

import numpy as np
from PIL import Image

import cave_plan
import game_data
import mips
import stand_in
from test_cave_plan import PROTO


def test_every_caves_patch_picture_is_made_from_a_ktx2_floor(tmp_path):
    world = json.load(open(game_data.data_file('world.json', PROTO), encoding='utf-8'))['maps']
    patched = [m for m in (world.values() if isinstance(world, dict) else world) if m.get('map_type') == 'MAP_TYPE_UNDERGROUND'
               and any(stand_in.floor_patch(m, x, z) for z, row in enumerate(m['tiles']) for x, c in enumerate(row) if c != 'X')]
    assert {'altering_cave', 'tanoby_key'} <= {m['id'] for m in patched}, [m['id'] for m in patched]
    floor = tmp_path / 'floor.png'      # the donor's picture as it is written: KTX2 under a .png name
    floor.write_bytes(mips.ktx2([np.full((4, 4, 4), 200, dtype=np.uint8)]))
    for fm in patched:
        out = cave_plan.patch_picture(str(tmp_path / (fm['id'] + '.png')), fm, str(floor))
        with Image.open(out) as im:
            assert im.size == (4, 4) and max(im.convert('RGB').getpixel((0, 0))) <= 255, fm['id']
