"""lg_eye (lg_iris): a two-layer eye a motion slides the iris of. Made-up materials and clips. Run: python -m pytest tools/letsgo/test_lg_iris.py"""
import gf2glb
import lg_iris


class Glb:
    def __init__(self, names):
        self.j = dict(materials=[dict(name=n) for n in names])
        self.pictures = []

    def image(self, path):
        self.pictures.append(path)
        return len(self.pictures) - 1

    def wrapped(self, texture, wrap):
        return texture


RAW = {'EyeL': [(0.0, 1.0), (0.5, 0.25)]}


def material(name, layered=True):
    return dict(name=name, values=dict(ColorUVScaleU=2.0, Layer1UVScaleU=2.0, ColorUVTranslateU=1.0, Layer1OverLerpValue=1.0),
                switches=dict(Layer1Enable=layered, SwitchPriority=True), colors={}, wraps={})


def clip(name, u):
    return dict(frames=21, fps=30, mats={name: {'Layer1UVTranslateU': (4, [(0, 0.0), (5, u)])}})


def pictures(mm, sampler):
    return '%s-%s.png' % (mm['name'], sampler) if sampler in ('L0ColTex', 'LyCol0Tex') else None


def test_a_layer_track_moves_the_iris_by_the_track_times_the_layer_scale():
    got = lg_iris.tracks(material('EyeL'), {'Hurt': clip('EyeL', 0.03), 'Idle': clip('EyeL', 0.0)}, True)
    assert got == {'Hurt': dict(frames=21, fps=30, keys=[[0, 0.0, 0.0], [5, 0.06, 0.0]])}


def test_a_two_layer_eye_that_moves_gets_both_pictures_and_its_numbers():
    g = Glb(['EyeL', 'Body'])
    mats = [material('EyeL'), material('Body')]
    assert lg_iris.attach(g, mats, {'Hurt': clip('EyeL', 0.03)}, pictures, {'EyeL': [2.0, 0.0]}, RAW, True) == ['EyeL']
    eye = g.j['materials'][0]['extras']['lg_eye']
    assert (eye['picture'], eye['layer']) == (0, 1) and eye['layer_scale'] == [2.0, 1.0] and eye['written'] == [2.0, 0.0] and eye['under']
    assert eye['range'] == [0.0, 0.25, 0.5, 1.0] and eye['wrap'] == [0, 0] == eye['layer_wrap']
    assert 'extras' not in g.j['materials'][1]


def test_a_one_layer_eye_and_a_still_iris_get_nothing():
    g = Glb(['EyeL'])
    assert lg_iris.attach(g, [material('EyeL', layered=False)], {'Hurt': clip('EyeL', 0.03)}, pictures, {'EyeL': [0.0, 0.0]}, RAW, True) == []
    assert lg_iris.attach(g, [material('EyeL')], {'Hurt': clip('EyeL', 0.0)}, pictures, {'EyeL': [0.0, 0.0]}, RAW, True) == []
    assert 'extras' not in g.j['materials'][0] and not g.pictures


def test_the_file_keeps_the_iris_pictures_it_names():
    """A save drops the textures no material samples and numbers the rest again. The iris's two were dropped and the record kept its old
    numbers: the game asked the file for a texture it does not hold, the file read as loading for good and no material of the model was
    drawn with its own (the Pokemon in VERMILION's house)."""
    g = gf2glb.GLB()
    g.j['textures'] = [dict(source=s, sampler=0) for s in range(4)]
    g.j['materials'] = [dict(name='EyeL', pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)),
                             extras=dict(lg=dict(tex=[0, -1]), lg_eye=dict(picture=2, layer=3)))]
    g.keep_used_textures()
    eye = g.j['materials'][0]['extras']['lg_eye']
    assert [g.j['textures'][eye[k]]['source'] for k in ('picture', 'layer')] == [2, 3]
    assert len(g.j['textures']) == 3
