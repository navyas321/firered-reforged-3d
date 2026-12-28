"""Land FireRed has where Let's Go's zone is all sea (R15; Route 21's north end): the cells a layer names as `land` are made ground."""
import os
import tempfile
import json
import struct

import gf2glb
import made_land
import make_zone


def source():
    """A model as gfbmdl.load gives one: one ground triangle whose picture repeats every four cells, and one sand triangle."""
    data = bytearray()
    for (x, z) in ((0, 0), (0, 8), (8, 0)):
        data += struct.pack('<8f', x * 100, 0, z * 100, 0, 1, 0, x / 4, z / 4)
    for (x, z) in ((0, 0), (0, 2), (2, 0)):
        data += struct.pack('<8f', x * 100, 0, z * 100, 0, 1, 0, x / 2, z / 2)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2)]
    materials = [dict(name='grass01_com_soil01_com', shader='FieldGroundShader01'), dict(name='cliff06_com_sand01_com', shader='FieldRockShader')]
    bone = dict(name='b', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))
    return dict(textures=[], materials=materials, bones=[bone], groups=[dict(bone=0, mesh=0)],
                meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=[3, 4, 5])], attrs=attrs, data=bytes(data))])


ZONE = dict(zone='sea', width=8, height=6, origin=[0, 0], cells=['~' * 8] * 4 + ['~~~...~~'] + ['~' * 8], heights=[[-50] * 8] * 4 + [[0] * 8] + [[-50] * 8])


def faces(model):
    """[(material, corners in cells, uvs)] of a made model."""
    return list(make_zone.triangles(model, (0, 0)))


def test_land_named_in_water_is_ground_with_a_sand_rim():
    land = {(2, 1), (3, 1), (3, 3)}
    model = made_land.islet(source(), sorted(land), ZONE)
    top, rim = [], []
    for material, corners, uv in faces(model):
        (top if all(abs(c[1]) < 1e-6 for c in corners) else rim).append((material, corners, uv))
    # the top: the zone's own ground over every named cell at the walked level, its picture as large as on Let's Go's ground
    assert {m for m, _, _ in top} == {0}      # (not two triangles a cell any more: an outer corner is rounded, below)
    for _, corners, uv in top:
        for c, t in zip(corners, uv):
            assert abs(t[0] - c[0] / 4) < 1e-5 and abs(t[1] - c[2] / 4) < 1e-5
    cells = {(int(sum(c[0] for c in k) / 3), int(sum(c[2] for c in k) / 3)) for _, k, _ in top}
    assert cells == land
    # the rim: sand, from the top down into the water, on the water's side only
    assert {m for m, _, _ in rim} == {1}
    assert all(min(c[1] for c in k) < -0.5 and max(c[1] for c in k) <= 1e-6 for _, k, _ in rim)
    middle = [(sum(c[0] for c in k) / 3, sum(c[2] for c in k) / 3) for _, k, _ in rim]
    # no sand lies over a cell's middle; at a rounded corner it starts inside the cell's square, no nearer its middle than the rounding
    assert not any((int(x), int(z)) in land and ((x - int(x) - 0.5) ** 2 + (z - int(z) - 0.5) ** 2) ** 0.5 < made_land.ROUND for x, z in middle)
    assert any(int(x) == 1 and int(z) == 1 for x, z in middle) and any(int(x) == 2 and int(z) == 0 for x, z in middle)


def test_the_made_land_s_outer_corners_are_round():
    model = made_land.islet(source(), [(3, 1), (4, 1)], ZONE)
    top = [c for _, k, _ in faces(model) if all(abs(c[1]) < 1e-6 for c in k) for c in k]
    ends = [(3, 1), (3, 2), (5, 1), (5, 2)]      # the four outer corners of the two cells together
    assert not any(abs(c[0] - x) < 0.05 and abs(c[2] - z) < 0.05 for c in top for x, z in ends)
    # where the two cells meet, the sides are straight
    assert any(abs(c[0] - 4) < 1e-5 and abs(c[2] - 1) < 1e-5 for c in top)
    # the round corner: every top vertex of it lies ROUND from the point ROUND in from both sides
    middle = (3 + made_land.ROUND, 1 + made_land.ROUND)
    arc = [c for c in top if c[0] < middle[0] - 1e-6 and c[2] < middle[1] - 1e-6]
    assert arc and all(abs(((c[0] - middle[0]) ** 2 + (c[2] - middle[1]) ** 2) ** 0.5 - made_land.ROUND) < 1e-5 for c in arc)
    # and the sand runs REACH out from it, under the water
    low = [c for _, k, _ in faces(model) for c in k if c[1] < -0.5 and c[0] < middle[0] and c[2] < middle[1]]
    far = max(((c[0] - middle[0]) ** 2 + (c[2] - middle[1]) ** 2) ** 0.5 for c in low)
    assert abs(far - (made_land.ROUND + made_land.REACH)) < 1e-5


def test_land_beside_walked_ground_has_no_rim_there():
    model = made_land.islet(source(), [(3, 3)], ZONE)
    middle = [(sum(c[0] for c in k) / 3, sum(c[2] for c in k) / 3) for _, k, _ in faces(model) if min(c[1] for c in k) < -0.1]
    assert middle and not any((int(x), int(z)) == (3, 4) for x, z in middle)


def test_the_land_is_asked_for_and_its_tall_grass_stands_on_it(tmp_path, monkeypatch):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'sea.json').write_text(json.dumps(dict(land=[[2, 1]], also=[dict(land=[[3, 1]], grass=[[3, 1]])])), encoding='utf-8')
    asked = make_zone.asked_of(str(tmp_path), 'sea')
    assert sorted(c for w, c in asked if w == 'land') == [[2, 1], [3, 1]]
    monkeypatch.setattr(make_zone, 'zone_glb', lambda model, *a, **k: (b'land %d' % len(model['meshes'][0]['data']), []))
    monkeypatch.setattr(make_zone, 'worn', lambda data: [])

    class Pieces:
        world = str(tmp_path)
        def piece(self, name, parts=None, opens=False):
            return 'pieces/clump.glb', [], []

    out, files = make_zone.make_things(asked, ZONE, source(), {}, None, Pieces(), str(tmp_path), print)
    assert [p['at'] for p in out if p['model'] == 'pieces/clump.glb'] == [[3.5, 0.0, 1.5]]
    islet = [p for p in out if p['model'] != 'pieces/clump.glb']
    assert len(islet) == 1 and islet[0]['at'] == [0, 0, 0] and islet[0]['model'] in files


def test_a_zone_with_no_ground_of_its_own_gets_a_floor_never_nothing():
    bare = source()
    bare['materials'] = [dict(name='searock02_com', shader='FieldObjectShader')] * 2
    assert made_land.islet(bare, [(2, 1)], ZONE) is None


def test_a_ground_kind_wears_the_material_under_the_donors_cells_of_that_kind():
    donor = dict(floor=['gs', 'gs'], floor_kinds={'g': 'grass', 's': 'sand'}, heights=[[0, 0], [0, 0]])
    flat = lambda material, x, z, y=0.0, size=1.0: (material, [(x, y, z), (x, y, z + size), (x + size, y, z + size)], None)
    faces = [flat(0, 0, 0), flat(0, 0, 1), flat(1, 1, 0), flat(1, 1, 1),
             flat(0, 1, 0, size=0.3),      # a tuft of the other ground over the sand
             flat(2, 1, 0, y=-1.0, size=3.0), flat(2, 1, 1, y=2.0)]      # the sea's bed below and a roof above are no ground
    assert made_land.under_cells(faces, donor, 'sand') == 1 and made_land.under_cells(faces, donor, 'grass') == 0
    assert made_land.under_cells(faces, donor, 'ice') is None


def test_ice_with_no_sheet_of_its_own_is_made_by_rule_and_named(tmp_path):
    """No tint of another surface: the rock's first picture was a shading ramp, and the ice read as flat pale plates."""
    from PIL import Image
    Image.new('RGBA', (4, 4), (80, 60, 40, 255)).save(tmp_path / 'rock.png')
    settings = dict(name='cliff002', maps=[dict(slot='ShadowToonTable', picture='rock')])
    lines = []
    model, made, folder = made_land.ice_sheet(settings, str(tmp_path), lines.append)
    assert [m['name'] for m in model['materials']] == ['ice_made', 'ice_frost'] == [m['name'] for m in made]
    with Image.open(folder + '/ice_made.png') as picture:
        rgb = picture.convert('RGB')
        r, g, b = rgb.resize((1, 1)).getpixel((0, 0))
        light = [sum(p) / 3 for p in rgb.getdata()]
    assert b > r and min(r, g, b) > 150      # pale, toward blue
    assert max(light) - min(light) >= 40, 'a sheet with streaks and veins, not one colour'
    assert any('ice sheet is made' in line for line in lines)



def test_making_an_ice_sheet_leaves_no_folder_in_the_temp_root(tmp_path, monkeypatch):
    """Setup made the ice sheet's three pictures in a folder of the temp root and left it there, once for every place that asks, on every
    player's PC at every install. The pictures belong beside the place's own unpacked ones, which go with the work folder."""
    temp, work = tmp_path / 'temp', tmp_path / 'work'
    texdir = work / 'unpacked'
    temp.mkdir()
    texdir.mkdir(parents=True)
    monkeypatch.setattr(tempfile, 'tempdir', str(temp))
    model, made, folder = made_land.ice_sheet(dict(name='cliff002', maps=[]), str(texdir), lambda line: None)
    assert not list(temp.iterdir())
    assert os.path.dirname(folder) == str(work) and os.path.isfile(os.path.join(folder, 'ice_made.png'))
