"""cave-own-colours (BUG-227b642e, BUG-c9bb7c76): a made cave's floor and walls lie no further than stand_in.COLOUR_FAR from FireRed's own colour for it."""
import json
import os
import sys

from PIL import Image

import import_letsgo_field as F
import stand_in
import tile_colour

sys.path.insert(0, os.path.join(F.PROTO, 'tools'))
import game_data  # noqa: E402

# the mean colours of the five Let's Go caves' floor and wall pictures, measured 12-22
FLOORS = {'r010d01': (99, 100, 92), 't004d01': (59, 64, 94), 'r023d01': (74, 61, 44), 'r020d01': (81, 111, 148), 'r011d01': (81, 66, 39)}
WALLS = {'r010d01': (113, 112, 102), 't004d01': (50, 61, 83), 'r023d01': (160, 141, 111), 'r020d01': (81, 111, 148), 'r011d01': (81, 66, 39)}


def test_no_made_cave_stays_further_from_firereds_colour_than_the_set_distance():
    with open(game_data.data_file('world.json', F.PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    maps = {m['id']: m for m in (world.values() if isinstance(world, dict) else world)}
    ids = F.sevii_maps(maps)
    assert len(ids) >= 67
    for mid in ids:
        want = tile_colour.cave_rgb(F.PROTO, mid)
        assert set(want) - {'ice'} == {'floor', 'wall'}, mid
        area = stand_in.donor(maps[mid])[0]
        for part, seen in (('floor', FLOORS), ('wall', WALLS)):
            others = list(seen.values())
            i, tint = stand_in.pick_colour(seen[area], others, want[part])
            got = want[part] if tint else seen[area] if i is None else others[i]
            assert stand_in.colour_far(got, want[part]) <= stand_in.COLOUR_FAR, (mid, part)


def test_a_tinted_picture_has_firereds_mean_and_keeps_its_shade(tmp_path):
    src = str(tmp_path / 'rock.png')
    im = Image.new('RGBA', (4, 4), (40, 50, 70, 255))
    im.paste((80, 90, 110, 255), (0, 0, 4, 2))
    im.save(src)
    for target in ((187, 201, 195), (30, 20, 10)):
        out = stand_in.tinted(src, target, str(tmp_path / 'tinted.png'))
        assert stand_in.colour_far(stand_in.mean_colour(out), target) <= 2, target
        px = Image.open(out).convert('RGB')
        assert px.getpixel((0, 0)) != px.getpixel((0, 3))


def test_the_importers_step_takes_a_nearer_cave_or_tints(tmp_path, monkeypatch):
    colour = {a: FLOORS[a] for a in FLOORS}
    for area, name in stand_in.CAVE_DONORS:
        (tmp_path / ('%s_%s.glb' % (area, name))).write_bytes(b'')
    monkeypatch.setattr(stand_in, 'glb_faces', lambda path: [('m', os.path.basename(path).split('_')[0], None)])
    monkeypatch.setattr(stand_in, 'outdoor_looks', lambda tris, own=None: dict(floor=own, wall=own, top=own))

    def picture(glb, mat, dest):
        Image.new('RGBA', (4, 4), colour[mat] + (255,)).save(dest, 'PNG')
        return dest

    monkeypatch.setattr(stand_in, 'material_picture', picture)
    monkeypatch.setattr(stand_in, 'picture_rate', lambda faces, mat: 1.0)
    for target, tint in (((80, 110, 150), False), ((187, 201, 195), True)):
        monkeypatch.setattr(tile_colour, 'cave_rgb', lambda proto, mid, t=target: dict(floor=t, wall=t))
        start = picture('', 't004d01', str(tmp_path / 'own.png'))
        pictures, rates, said = dict(floor=start), dict(floor=1.0), []
        F.own_colours('made_up', {}, pictures, rates, None, str(tmp_path), said.append)
        assert stand_in.colour_far(stand_in.mean_colour(pictures['floor']), target) <= stand_in.COLOUR_FAR, target
        assert ('tinted' in said[0]) is tint, said


def test_what_the_wall_file_wears_is_coloured_after_it_is_read_again(tmp_path, monkeypatch):
    """The walls' pictures were read from the donor's file again after the colouring, so the walls kept the donor's colour."""
    want = (187, 201, 195)
    monkeypatch.setattr(tile_colour, 'cave_rgb', lambda proto, mid: dict(floor=want, wall=want))
    monkeypatch.setattr(stand_in, 'CAVE_DONORS', ())
    pictures, mesh_pics = {}, {}
    for held, names in ((pictures, ('wall', 'top', 'wall2', 'ledge', 'lip')), (mesh_pics, ('cliff_piece',))):
        for name in names:
            path = str(tmp_path / (name + '.png'))
            Image.new('RGBA', (4, 4), (59, 64, 94, 255)).save(path)
            held[name] = path
    F.colour_walls('made_up', {}, pictures, {}, mesh_pics, None, str(tmp_path), lambda line: None)
    for name, path in list(pictures.items()) + list(mesh_pics.items()):
        assert stand_in.colour_far(stand_in.mean_colour(path), want) <= 2, name
    src = open(F.__file__, encoding='utf-8').read()
    assert src.index('sevii_wall_pictures(made_,') < src.index('colour_walls(mid, fm, pics_') < src.index('stand_in.write_faces(dst, faces_out, pics_')
