"""route19-bed-lime: a bed laid in the nearest land's ground wears that material's sand or rock picture, not its lawn picture, when the material has one. Made-up material lists: no game file.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_bed_not_lawn.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules  # noqa: E402
import wet_rules  # noqa: E402


def with_materials(monkeypatch, names):
    monkeypatch.setattr(harbour_rules, '_read', lambda f: ({'materials': [{'name': n} for n in names]}, None))


def test_a_lawn_picture_bed_wears_the_materials_rock_picture(monkeypatch):
    with_materials(monkeypatch, ['rock01_com_grass01_com|grass01_com', 'rock01_com_grass01_com|rock01_com'])
    assert wet_rules.bed_not_lawn('rock01_com_grass01_com|grass01_com', ['a.glb']) == ('a.glb', 'rock01_com_grass01_com|rock01_com')


def test_a_picture_that_is_no_lawn_and_a_material_of_lawn_alone_are_kept(monkeypatch):
    with_materials(monkeypatch, ['rock01_com_grass01_com|grass01_com', 'rock01_com_grass01_com|rock01_com'])
    assert wet_rules.bed_not_lawn('rock01_com_grass01_com|rock01_com', ['a.glb']) is None
    with_materials(monkeypatch, ['grass01_com|grass01_com'])
    assert wet_rules.bed_not_lawn('grass01_com|grass01_com', ['a.glb']) is None
