"""G18 (decided for the owner 12-21): the glass of a machine's tubes (BlendMode 5 glass of any room piece) is written see-through (alphaMode BLEND), as the field
writer writes a light card; glass the shader makes opaque (BlendMode 0, a window's FieldWindowShader) and every other material stay as they were.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_glass_blend.py"""
import json
import os
import struct
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_kit as kit  # noqa: E402
import scenery_kinds  # noqa: E402


def mat(name, shader='FieldObjectShader_Emission', blend=5, **sw):
    return dict(name=name, shader=shader, maps=[], wraps={}, switches=dict(sw), values={'BlendMode': blend}, colors={})


def written(materials):
    """The materials of a piece cut from a made-up model with one triangle of each material, as the GLB says them."""
    m = dict(textures=[], shaders=[], material_names=[], materials=materials, groups=[], meshes=[], bones=[])
    cols = {0: [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)]}
    nrm = [(0.0, 0.0, 1.0)] * 3
    tris = [(i, (0, 1, 2), cols, nrm) for i in range(len(materials))]
    with tempfile.TemporaryDirectory() as d:
        out = os.path.join(d, 'p.glb')
        kit.piece_from_tris(m, d, tris, out, (0, 0, 0))
        raw = open(out, 'rb').read()
    n = struct.unpack_from('<I', raw, 12)[0]
    return {x['name']: x for x in json.loads(raw[20:20 + n])['materials']}


def test_the_glass_the_shader_blends_is_written_blend_and_the_rest_is_not():
    got = written([mat('glass01_t001r0301'), mat('glass03_t011r04'), mat('glass04_t011r04', 'FieldObjectShader_room'),
                   mat('glass01_com_fs', 'FieldWindowShader', blend=0), mat('machine01_t001r0301', blend=0), mat('machinewave01_t001r0301')])
    assert [got[n].get('alphaMode') for n in ('glass01_t001r0301', 'glass03_t011r04', 'glass04_t011r04')] == ['BLEND'] * 3
    for n in ('glass01_com_fs', 'machine01_t001r0301', 'machinewave01_t001r0301'):
        assert 'alphaMode' not in got[n], n


def test_which_names_are_glass():
    assert scenery_kinds.is_glass('glass02_t007r08') and not scenery_kinds.is_glass('window31_com') and not scenery_kinds.is_glass('stairs_glass')
    assert scenery_kinds.is_see_through_glass(mat('glass01_x')) and not scenery_kinds.is_see_through_glass(mat('glass01_x', blend=0))


def test_the_rooms_writer_asks_for_it_in_both_its_writers():
    here = os.path.dirname(os.path.abspath(__file__))
    assert 'soft=scenery_kinds.is_glass' in open(os.path.join(here, 'import_letsgo_rooms.py'), encoding='utf-8').read()
    assert 'is_see_through_glass(mat)' in open(os.path.join(here, 'import_letsgo_kit.py'), encoding='utf-8').read()


def test_the_row_names_the_two_rooms_that_have_such_glass_in_the_1_3_0_files():
    """Read from the made rooms of the 1.3.0 line import (1531 room files): glass with blend5 and no alphaMode is in two pieces only."""
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_rooms')
    row = json.load(open(os.path.join(root, 'machine-glass-is-see-through.json'), encoding='utf-8'))
    assert row['at'] == '1.3.0' and sorted(row['areas']) == ['PalletTown_ProfessorOaksLab', 'SilphCo_9F']
