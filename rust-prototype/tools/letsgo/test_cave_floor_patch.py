"""BUG-3d511dda (Rock Tunnel 1F and B1F): grey plates lay on the sand and floated beside the path. They are Let's Go's grd005_r010d01 patches:
every one of their 1492 (1F) and 1552 (B1F) triangles lies within a hundredth of a tile above the floor's own ground (greenblend01), the base layer
below the floor's sand and the soil layer (the grey rock picture, vertex alpha 0.6 to 1) between the floor's two layers. The soft edge Let's Go gives
such a patch comes from a mask picture the game does not read, so each drew as a hard-edged grey rectangle over the sand. A cave leaves the family out
(letsgo_kinds.json `floor_patches`) and the floor under it shows. Cave materials only: outdoors nothing changes."""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import scenery_kinds  # noqa: E402

PATCH = ['grd005_r010d01|grd001_01_r010d01', 'grd005_r010d01|grd005_r010d01_soil']
FLOOR = ['greenblend01_com|grd001_01_r010d01', 'greenblend01_com|grd003_01_r010d01_soil', 'grd007_01_r010d01|grd007_01_r010d01',
         'cliff001_01_r010d01_grd002_01|cliff001_01_r010d01', 'grd007_r004d01|grd001_01_r023d01', 'grd009_r004d02|grd009_r004d02']


def test_the_patch_family_is_named_and_the_floor_is_not():
    for n in PATCH:
        assert scenery_kinds.is_floor_patch(n), n
    for n in FLOOR + [None, '']:
        assert not scenery_kinds.is_floor_patch(n), n


def test_a_cave_leaves_a_floor_patch_and_an_edge_card_out_and_nothing_else():
    for n in PATCH:
        assert gf2glb.is_cave_left_out(dict(name=n, shader='FieldGroundShader01', values=dict(BlendMode=0))), n
    assert gf2glb.is_cave_left_out(dict(name='rockmask02', shader='FieldGrassShader02', values=dict(BlendMode=5)))
    for n in FLOOR:
        assert not gf2glb.is_cave_left_out(dict(name=n, shader='FieldGroundShader01', values=dict(BlendMode=0))), n
    assert not gf2glb.is_cave_left_out(dict(shader='FieldGroundShader01'))


def test_the_importer_asks_for_it_in_a_cave_only():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "leave_out=gf2glb.is_cave_left_out if md['cave'] else None" in src
    assert not re.search(r"leave_out=gf2glb\.is_edge_card if md\['cave'\]", src)
