"""lorelei-glass-walls (census p2-03): Lorelei's house showed a grey picture with bright diagonal bands over its wall: a window's glass.
The wall's second picture (wall_trim) is the material with the next most upright area at the room's bounds; the donor s001r0101 holds a window front
there whose glass (`window_glass01`, drawn blended: BlendMode 5) is 26% of it. A material drawn blended, or by the window shader, is no
picture of a wall, a floor or a skirting. By how it is drawn, not by its name.
The first tests need no game file; the last reads your own Let's Go files (FIRERED_LETSGO_ROMFS).
usage: python -m pytest test_see_through_pictures.py
"""
import os
import sys
import tempfile

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
needs_files = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")


def test_the_window_shader_is_see_through():
    assert rooms.see_through({"name": "any_name", "shader": "FieldWindowShader", "values": {"BlendMode": 0}})


def test_a_blended_picture_is_see_through_only_when_grey(tmp_path, monkeypatch):
    from PIL import Image
    Image.new("RGB", (8, 8), (120, 122, 121)).save(tmp_path / "glass.png")
    Image.new("RGB", (8, 8), (40, 160, 200)).save(tmp_path / "colour.png")
    decal = Image.new("RGBA", (8, 8), (90, 90, 90, 160))
    decal.putpixel((0, 0), (0, 0, 0, 0))
    decal.resize((64, 64), Image.NEAREST).save(tmp_path / "bubble.png")
    mat = {"name": "m", "shader": "FieldObjectShader_room", "values": {"BlendMode": 5}}

    class Fake:
        m = {}
    monkeypatch.setattr(rooms.gf2glb, "choose", lambda *a: ("Texture01", None))
    for name, seen in (("glass", True), ("colour", False), ("bubble", False)):
        monkeypatch.setattr(rooms.gf2glb, "tex_name", lambda m, mat, sh, name=name: name)
        assert rooms.see_through(mat, Fake(), str(tmp_path)) is seen, name


def test_an_opaque_material_is_not_whatever_its_name():
    assert not rooms.see_through({"name": "window_glass01_but_opaque", "shader": "FieldObjectShader_room", "values": {"BlendMode": 0}})
    assert not rooms.see_through({"name": "wall02", "shader": "FieldObjectShader_room", "values": {}})
    assert not rooms.see_through({"name": "x", "shader": "FieldObjectShader_room", "values": {"BlendMode": 5}})   # no picture to judge: a surface


@needs_files
def test_lorelei_houses_wall_band_is_not_the_glass():
    m = rooms.Model(ROMFS, "s001r01/s001r0101_00")
    tex = rooms.textures_for(ROMFS, m.folder, tempfile.mkdtemp())
    assert "glass" not in rooms.wall_texture(m, tex)[0]
    trim = rooms.wall_trim(m, tex)           # the second picture of the wall, the band over its skirting: it was the window's glass (26% of the upright area)
    assert trim is None or "glass" not in trim["texture"], trim
