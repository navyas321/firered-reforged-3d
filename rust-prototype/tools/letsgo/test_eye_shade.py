"""The shaded side of a layered eye (research: the dark hole in NIDORAN M's eye in the shade): the layer baked into an eye's colour picture
(char2glb.eye_layered) is baked into its shadow picture (ColSdw0Tex) too, so the shader's shaded side shows the iris and the sclera where the
colour picture does. Made-up pictures, no game files."""
import os, sys, tempfile
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import char2glb


def make(work):
    """A 64 x 64 eye sheet (2 x 2 frames of 32): the colour picture is skin with a clear window in each frame, the shadow picture the same
    in a darker colour; the layer is a white picture with a red dot."""
    for name, skin in (('p_Eye_col', (200, 120, 160)), ('p_Eye_sdw', (80, 40, 60))):
        a = np.zeros((64, 64, 4), np.uint8)
        a[..., :3] = skin
        a[..., 3] = 255
        for fy in (0, 32):
            for fx in (0, 32):
                a[fy + 8:fy + 24, fx + 8:fx + 24, :] = (0, 0, 0, 0)       # the clear window (black, no alpha: what the files hold)
        Image.fromarray(a, 'RGBA').save(os.path.join(work, name + '.png'))
    lay = np.full((128, 128, 4), 255, np.uint8)
    lay[48:80, 48:80, :3] = (200, 0, 0)
    Image.fromarray(lay, 'RGBA').save(os.path.join(work, 'p_Iris_col.png'))


def material():
    return dict(name='EyeL', values=dict(ColorUVScaleU=2.0, ColorUVScaleV=2.0, Layer1UVScaleU=4.0, Layer1UVScaleV=4.0),
                switches=dict(Layer1Enable=True, SwitchPriority=True), wraps={}, colors={})


def test_the_shadow_picture_gets_the_eye_layer_too():
    mat = material()
    m = dict(materials=[mat], textures=['p_Eye_col', 'p_Eye_sdw', 'p_Iris_col'])
    mat['maps'] = [('Col0Tex', 0), ('ColSdw0Tex', 1), ('LyCol0Tex', 2)]
    raw = [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)]
    with tempfile.TemporaryDirectory() as work:
        make(work)
        char2glb.SHADE_OF.clear()
        lit = char2glb.eye_layered(work, 'p_Eye_col', 'p_Iris_col', mat, raw, False)
        char2glb.eye_shade_layered(m, mat, work, lit, 'p_Iris_col', raw, False, None)
        assert lit in char2glb.SHADE_OF, 'the shadow picture was not baked'
        shade = np.asarray(Image.open(os.path.join(work, char2glb.SHADE_OF[lit] + '.png')).convert('RGBA'))
        colour = np.asarray(Image.open(os.path.join(work, lit + '.png')).convert('RGBA'))
        window = (slice(8, 24), slice(8, 24))
        assert (colour[window][..., 3] == 255).all(), 'the colour picture still has clear texels in the eye'
        assert (shade[window][..., 3] == 255).all(), 'the shadow picture has clear texels in the eye'
        assert shade[window][..., :3].astype(int).sum(axis=-1).min() > 0, 'the shaded eye is black'
        assert (shade[0:4, 0:4, :3] == (80, 40, 60)).all(), 'the shadow picture outside the eye is untouched'


def test_a_material_without_a_shadow_picture_is_left_alone():
    mat = material()
    m = dict(materials=[mat], textures=['p_Eye_col', 'p_Iris_col'])
    mat['maps'] = [('Col0Tex', 0), ('LyCol0Tex', 1)]
    with tempfile.TemporaryDirectory() as work:
        make(work)
        char2glb.SHADE_OF.clear()
        char2glb.eye_shade_layered(m, mat, work, 'x', 'p_Iris_col', [(0.0, 0.0), (0.5, 0.5)], False, None)
        assert char2glb.SHADE_OF == {}


if __name__ == '__main__':
    test_the_shadow_picture_gets_the_eye_layer_too()
    test_a_material_without_a_shadow_picture_is_left_alone()
    print('ok')
