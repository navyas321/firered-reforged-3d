"""The cell of its sheet a Pokemon's eye or mouth rests on (EY-11).

Let's Go lays an eye or mouth sheet twice across and adds the colour translate before that scale: (raw + translate) x scale. The
sheets are two cells across and four down; cell 0, the left column of the top row, is the neutral open face. Every number below is
read from the kind's own pack. Run: python -m pytest tools/letsgo/test_face_cells.py
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import char2glb
import eye_steps

MIRROR = 2


def material(name, translate, scale=(2.0, 1.0), layer=False, base=(0, 0)):
    values = dict(ColorUVScaleU=scale[0], ColorUVScaleV=scale[1], ColorUVTranslateU=translate[0], ColorUVTranslateV=translate[1],
                  ColorBaseU=base[0], ColorBaseV=base[1])
    return dict(name=name, shader='PokeDefaultShader', values=values, switches=dict(Layer1Enable=layer), maps=[], wraps=dict(L0ColTex=(MIRROR, 0)))


def samples(raw):
    """Points across the raw range (u from, u to, v from, v to), as a mesh's corners."""
    u0, u1, v0, v1 = raw
    return [(float(u), float(v)) for u in np.linspace(u0, u1, 9) for v in np.linspace(v0, v1, 9)]


def rest(mat, raw):
    """The translate the importer writes this material at (char2glb.material_rules, the Pokemon path)."""
    pts = samples(raw)
    model = dict(materials=[mat], textures=[])
    poly = dict(material=0, faces=list(range(len(pts))))
    _, t, _, _ = char2glb.material_rules(model, mat, '.', None, poly, {3: pts}, True)
    return t


def cell(mat, raw, written, closed=(0.0, 0.0), one_column=True):
    """(cell index, (u from, v from, u to, v to) on the sheet) of the written picture coordinates, through the mirror across U."""
    v = mat['values']
    uv = np.array(char2glb.written_uv(samples(raw), (v['ColorUVScaleU'], v['ColorUVScaleV']), written, True)) + closed
    u = uv[:, 0] % 2.0
    u = np.where(u > 1.0, 2.0 - u, u)
    vv = uv[:, 1] - np.floor(uv[:, 1].min() + 1e-6)
    rect = (u.min(), vv.min(), u.max(), vv.max())
    column = int((rect[0] + rect[2]) / 2 * 2)
    row = int((rect[1] + rect[3]) / 2 * 4)
    assert one_column is False or rect[2] - rect[0] <= 0.5 + 1e-6, 'the face straddles two columns: %s' % (rect,)
    return row * 2 + column, tuple(round(float(x), 3) for x in rect)


# kind: (material, translate, layer, raw range, the rectangle it rests on)
EYES = {
    'BULBASAUR': ('EyeL', (1.0, 0), True, (1.019, 1.236, 2.769, 2.975), (0.038, 0.025, 0.472, 0.231)),
    'CHARMANDER': ('Eye', (1.0, 0), False, (0.758, 1.242, 1.755, 1.969), (0.0, 0.031, 0.484, 0.245)),
    'SQUIRTLE': ('Eye', (1.0, 0), False, (0.798, 1.202, 1.757, 1.992), (0.0, 0.008, 0.404, 0.243)),
    'PIKACHU': ('EyeL', (1.0, 0), False, (1.006, 1.243, 1.766, 1.985), (0.012, 0.015, 0.486, 0.234)),
    'EEVEE': ('Eye', (1.0, 0), False, (0.764, 1.236, 1.766, 1.977), (0.0, 0.023, 0.472, 0.234)),
}


def test_the_five_first_partners_rest_on_the_neutral_open_eye():
    for kind, (name, t, layer, raw, rect) in EYES.items():
        mat = material(name, t, layer=layer)
        got = cell(mat, raw, rest(mat, raw))
        assert got[0] == 0, '%s rests on cell %d' % (kind, got[0])
        assert np.allclose(got[1], rect, atol=0.002), '%s: %s' % (kind, got[1])


# The mouths the old writing put on another cell, on sheets two cells across: dex: (translate, raw range).
MOUTHS = {
    25: ((1.0, 0), (0.824, 1.175, 2.756, 2.994)), 26: ((1.0, 0), (0.878, 1.122, 2.774, 2.98)), 36: ((1.0, 0), (0.756, 1.244, 2.757, 2.992)),
    37: ((1.0, 0), (0.787, 1.213, 3.767, 3.978)), 39: ((1.0, 0), (0.76, 1.24, 2.765, 2.985)), 40: ((1.0, 0), (0.766, 1.234, 2.756, 2.994)),
    43: ((1.0, 0), (0.772, 1.228, 2.76, 2.986)), 45: ((1.0, 0), (0.758, 1.241, 2.76, 2.984)),
    103: ((1.0, 0), (0.759, 1.241, 5.79, 5.96)), 109: ((1.75, 0.5), (0.011, 0.489, 2.808, 2.948)), 113: ((1.0, 0), (0.769, 1.231, 2.767, 2.986)),
    115: ((1.0, 0), (0.795, 1.205, 2.757, 2.992)), 122: ((1.0, 0.5), (0.755, 1.245, 2.775, 2.973)), 133: ((1.0, 0), (0.769, 1.231, 2.773, 2.985)),
    134: ((1.0, 0), (0.765, 1.235, 2.785, 2.979)), 136: ((1.0, 0), (0.784, 1.216, 3.787, 3.988)), 143: ((1.0, 0), (0.795, 1.205, 2.756, 2.994)),
    147: ((1.0, 0), (0.882, 1.118, 2.758, 2.994)), 148: ((1.0, 0), (0.838, 1.162, 2.757, 2.993)), 151: ((1.0, 0), (0.789, 1.211, 2.77, 2.981)),
}


def test_the_mouths_rest_in_the_left_column_on_the_row_their_translate_names():
    for dex, (t, raw) in MOUTHS.items():
        mat = material('Mouth', t)
        got = cell(mat, raw, rest(mat, raw))
        # V is laid once: a translate of half the sheet is two rows down.
        assert got[0] == (4 if t[1] == 0.5 else 0), 'dex %d rests on cell %d, %s' % (dex, got[0], got[1])


def test_a_mouth_drawn_across_the_middle_of_its_sheet_stays_across_it():
    """EXEGGCUTE's mouth sheet is one face wide, drawn about the picture's middle line."""
    for raw in ((0.134, 0.366, 4.755, 4.995), (0.007, 0.495, 5.755, 5.995)):
        mat = material('MouthA', (1.0, 0))
        _, rect = cell(mat, raw, rest(mat, raw), one_column=False)
        assert abs((rect[0] + rect[2]) / 2 - 0.5) < 0.01, rect


def test_an_eye_laid_once_is_written_as_before():
    """JIGGLYPUFF's, WIGGLYTUFF's and FLAREON's eyes: one sheet across, the translate is what the material holds."""
    for name, t, base, layer in (('EyeL', (1.0, 0), (1.0, 0), True), ('EyeR', (1.0, 0), (1.0, 0), True), ('Eye', (1.0, 0), (1.0, 0), False)):
        mat = material(name, t, scale=(1.0, 1.0), layer=layer, base=base)
        assert rest(mat, (0.263, 0.487, 1.763, 1.987)) == t


def test_a_body_picture_is_written_as_before():
    mat = material('BodyA', (1.0, 0))
    assert rest(mat, (0.1, 0.4, 0.1, 0.4)) == (1.0, 0)


def test_the_shut_eye_is_on_the_same_cell_as_before():
    """PIKACHU's closed step: the clip sets (1.0, 0.5); from the resting place that is two rows down, the closed lid."""
    mat = material('EyeL', (1.0, 0))
    raw = EYES['PIKACHU'][3]
    written = rest(mat, raw)
    du, dv = eye_steps.face_shift((1.0, 0.5), (1.0, 0.0), (2.0, 1.0))
    assert (du, dv) == (0.0, -0.5)
    assert cell(mat, raw, written, closed=(du, -dv))[0] == 4


def test_a_person_s_face_is_written_as_before(monkeypatch):
    mat = dict(name='Eye', values=dict(ColorUVScaleU=2.0, ColorUVTranslateU=1.0), switches={})
    for person in ('tr0022_00_red', 'tr0089_00_blue'):      # RED, and the girl player's model
        monkeypatch.setattr(char2glb, 'CURRENT_PACK', person)
        assert char2glb.face_translate(mat) == (1.0, 0.0)
    monkeypatch.setattr(char2glb, 'CURRENT_PACK', 'pm0025_00')
    assert char2glb.face_translate(mat) == (2.0, 0.0)
