"""bdsp_shading.py: the slots and colours of a made-up material."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_shading as sh

TEX = {'_Col0Tex': 0, '_ColSdw0Tex': 1, '_AmbientTex': 2, '_LightTblTex': None}
COL = {'_ConstantColorSd0': (0.2, 0.3, 0.4, 1.0), '_RimColor': (0.9, 0.8, 0.7, 1.0)}


def test_shading_off_writes_the_flat_look_the_colour_picture_alone():
    lg = sh.char_lg('Standard', TEX, COL, shaded=False)
    assert lg['tex'] == [0, -1, -1, -1, -1, -1] and lg['kind'] == 8
    assert sh.pictures_wanted(False) == ('_Col0Tex',)


def test_shading_on_fills_the_slots_the_material_has_pictures_for():
    lg = sh.char_lg('Standard', TEX, COL, shaded=True)
    assert lg['tex'] == [0, 1, 2, -1, -1, -1], 'no light table picture: that slot stays empty'
    assert sh.pictures_wanted(True) == sh.SLOT_PROPS


def test_colours_come_from_the_material_and_default_to_lets_gos():
    lg = sh.char_lg('Standard', TEX, COL, shaded=False)
    assert lg['shadow'] == [0.2, 0.3, 0.4] and lg['rim_color'] == [0.9, 0.8, 0.7] and lg['deep_color'] == [0.49, 0.52, 0.7]
    lg = sh.char_lg('Standard', {}, {'_ShadowColor': (0.1, 0.1, 0.1, 1)}, shaded=False)
    assert lg['tex'] == [-1] * 6 and lg['shadow'] == [0.1, 0.1, 0.1] and lg['rim_color'] == [1.0, 1.0, 1.0]


def test_the_switch_is_the_environment_and_is_off_by_default():
    assert not sh.shading_on({}) and not sh.shading_on({'FR3D_BDSP_SHADING': '0'}) and sh.shading_on({'FR3D_BDSP_SHADING': '1'})
