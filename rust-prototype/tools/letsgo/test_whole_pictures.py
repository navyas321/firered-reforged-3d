"""The pictures a map run derives. A run cut off in the middle of a map (Setup closed) leaves a half written picture in the part's work folder; the next run takes it as made.
Every derived picture is written under a temp name and put in place whole, and one that cannot be read is made again."""
import io
import os

from PIL import Image

import cave_plan
import gf2glb
import mips
import stand_in


def cut_off(path):
    Image.new('RGBA', (32, 32), (10, 20, 30, 255)).save(path, format='PNG')
    b = open(path, 'rb').read()
    open(path, 'wb').write(b[:len(b) // 3])


def whole(path):
    with Image.open(path) as im:
        im.load()


def donor_picture(path):
    """A picture as material_picture takes it out of a made glb: the KTX2 the importers write, under a .png name."""
    png = io.BytesIO()
    Image.new('RGB', (8, 8), (100, 90, 80)).save(png, format='PNG')
    open(path, 'wb').write(mips.picture(png.getvalue()))
    return path


def test_the_patch_picture_of_a_donor_floor_is_made(tmp_path, monkeypatch):
    """The stop of the map run (altering_cave): cave_plan.patch_picture could not read the floor picture, a KTX2 file under a .png name."""
    monkeypatch.setattr(cave_plan.stand_in, 'floor_patch', lambda fm, x, z: x == 0)
    import tile_colour
    monkeypatch.setattr(tile_colour, 'metatile_rgb', lambda *a: (100, 100, 100))
    fm = dict(tiles=['..'], cells=[1, 2], tilesets=[])
    out = str(tmp_path / 'patch.png')
    cave_plan.patch_picture(out, fm, donor_picture(str(tmp_path / 'floor.png')))
    whole(out)


def test_the_plank_picture_is_made_from_a_donor_picture(tmp_path):
    out = str(tmp_path / 'planks.png')
    stand_in.plank_picture(donor_picture(str(tmp_path / 'deck.png')), out)
    whole(out)


def test_a_made_glb_is_put_in_place_whole(tmp_path, monkeypatch):
    seen = []
    monkeypatch.setattr(gf2glb.bntx, 'put_whole', lambda tmp, to: (seen.append(to), os.replace(tmp, to)))
    dest = str(tmp_path / 'a.glb')
    gf2glb.GLB().save(dest)
    assert seen == [dest]


def test_the_floor_picture_of_a_cave_donor_is_written_whole(tmp_path, monkeypatch):
    """The stop of the map run: cave_plan.patch_picture could not read `<area>_<name>_floor.png` that material_picture had written in place."""
    dest = str(tmp_path / 'r010d01_floor.png')
    cut_off(dest)
    seen = []
    monkeypatch.setattr(gf2glb.bntx, 'put_whole', lambda tmp, to: (seen.append(to), os.replace(tmp, to)))
    glb = str(tmp_path / 'm.glb')
    png = str(tmp_path / 's.png')
    Image.new('RGB', (8, 8), (9, 9, 9)).save(png)
    data = open(png, 'rb').read()
    import json
    import struct
    js = json.dumps(dict(materials=[dict(name='floor', pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)))], textures=[dict(source=0)],
                         images=[dict(bufferView=0)], bufferViews=[dict(byteOffset=0, byteLength=len(data))])).encode()
    js += b' ' * (-len(js) % 4)
    open(glb, 'wb').write(struct.pack('<III', 0x46546C67, 2, 28 + len(js) + len(data)) + struct.pack('<II', len(js), 0x4E4F534A) + js
                          + struct.pack('<II', len(data), 0x004E4942) + data)
    assert stand_in.material_picture(glb, 'floor', dest) == dest
    whole(dest)
    assert seen == [dest]


def test_the_plank_picture_is_written_whole(tmp_path, monkeypatch):
    seen = []
    monkeypatch.setattr(gf2glb.bntx, 'put_whole', lambda tmp, to: (seen.append(to), os.replace(tmp, to)))
    src, dst = str(tmp_path / 's.png'), str(tmp_path / 'd.png')
    Image.new('RGB', (8, 8), (9, 9, 9)).save(src)
    stand_in.plank_picture(src, dst)
    assert seen == [dst]
