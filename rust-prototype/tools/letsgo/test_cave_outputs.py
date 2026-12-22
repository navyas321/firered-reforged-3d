"""cave-own-colours over make_sevii's own outputs: every picture the cave's files wear has FireRed's colour, whichever step read it from the donor last
(#1712 coloured the pictures and a later step read the walls' again from the donor's file). A made-up donor in dark blue-grey, a made-up cave, the
whole step."""
import glob
import io
import json
import os
import shutil
import struct

import pytest
from PIL import Image

import gf2glb
import import_letsgo_field as F
import stand_in
import tile_colour

WANT = (187, 201, 195)


def donor_file(path, folder):
    """A donor of one floor, one cliff of two tiles' height and the cliff's top, all dark blue-grey."""
    faces, pictures = {}, {}
    for n, mat in enumerate(('grd007_01_t004d01', 'cliff001_01_t004d01', 'cliff002_01_t004d01')):
        pictures[mat] = os.path.join(folder, mat + '.png')
        Image.new('RGB', (4, 4), (59, 64, 94 + n)).save(pictures[mat])
    flat = lambda x0, x1, y: [(x0, y, 0.0), (x0, y, 4.0), (x1, y, 4.0), (x1, y, 0.0)]
    faces['grd007_01_t004d01'] = [flat(0.0, 8.0, 0.0)]
    faces['cliff001_01_t004d01'] = [[(float(x), 0.0, 0.0), (x + 1.0, 0.0, 0.0), (x + 1.0, 2.0, 0.0), (float(x), 2.0, 0.0)] for x in range(8)]
    faces['cliff002_01_t004d01'] = [flat(0.0, 2.0, 2.0)]
    stand_in.write_faces(path, faces, pictures, {m: 1.0 for m in faces})


def pictures_of(path):
    """{material: mean colour} of every material of the glb that wears a picture."""
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j, start, out = json.loads(b[20:20 + n]), 20 + n + 8, {}
    for mat in j.get('materials', []):
        tex = mat.get('pbrMetallicRoughness', {}).get('baseColorTexture')
        if tex is None:
            continue
        image = j['textures'][tex['index']]
        image = image.get('source', image.get('extensions', {}).get('KHR_texture_basisu', {}).get('source'))
        view = j['bufferViews'][j['images'][image]['bufferView']]
        at = start + view.get('byteOffset', 0)
        held = io.BytesIO(b[at: at + view['byteLength']])
        name = os.path.join(os.path.dirname(path), '_seen')
        open(name, 'wb').write(held.getvalue())
        out[mat.get('name', '')] = stand_in.mean_colour(name)
        os.remove(name)
    return out


def test_every_picture_of_a_made_caves_files_has_fireireds_colour(tmp_path, monkeypatch):
    work, out = tmp_path / 'work', tmp_path / 'out'
    work.mkdir()
    out.mkdir()
    donor = str(tmp_path / 'donor.glb')
    donor_file(donor, str(tmp_path))

    class Models:
        def __init__(self):
            self.work = str(work)

        def get(self, *a, **k):
            return dict(tmp=None, texdir=None)

        def aparts(self, rec):
            return []

    monkeypatch.setattr(gf2glb, 'convert', lambda tmp, texdir, dest, **k: shutil.copy(donor, dest))
    monkeypatch.setattr(stand_in, 'CAVE_DONORS', ())
    monkeypatch.setattr(tile_colour, 'cave_rgb', lambda proto, mid: dict(floor=WANT, wall=WANT))
    rows = ['XXXXXXX', 'X.....X', 'X..X..X', 'X.....X', 'XXXXXXX']
    fm = dict(id='made_up_cave', tiles=rows, behaviors=[0] * 35, cells=[3 << 12] * 35, warps=[], map_type='MAP_TYPE_UNDERGROUND',
              tilesets=['primary/general', 'secondary/cave'])
    F.make_sevii('made_up_cave', fm, Models(), str(out), log=lambda line: None)
    files = [p for p in glob.glob(str(out / '*.glb'))]
    assert len(files) >= 2, files
    seen = 0
    for path in files:
        for material, colour in pictures_of(path).items():
            assert stand_in.colour_far(colour, WANT) <= stand_in.COLOUR_FAR, (os.path.basename(path), material, colour)
            seen += 1
    assert seen >= 2
