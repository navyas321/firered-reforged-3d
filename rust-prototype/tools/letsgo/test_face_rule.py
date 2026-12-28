"""The face cells by Let's Go's own rule (reports/face-cells-design-1227.md; BUG-5e1a7bca): place = (raw - (ColorUVTranslate + ColorBase))
x ColorUVScale. Made-up packs and a made-up sheet of 2 x 4 cells, each cell one colour, cell 8 (column 2, row 4) plain red.
Run: python -m pytest tools/letsgo/test_face_rule.py"""
import os
import sys

import numpy as np
import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import char2glb
import eye_steps
import face_filler
import lg_motion
from test_lg_faces import clip, fixed, keyed, machine, motion, U, V

MIRROR_U = (2, 0)
PIKACHU = dict(scale=(2.0, 1.0), t=(1.0, 0.0), base=(0.0, 0.0), raw=((0.756, 0.994), (1.766, 1.985)))
GRIMER = dict(scale=(1.0, 1.0), t=(1.0, 0.0), base=(1.0, 0.0), raw=((0.010, 0.490), (2.777, 2.973)))
# the eight cells of the eye table, ten frames each: (U, V)
CELLS = [(u, v) for u in (1.0, 0.5) for v in (0.0, 0.25, 0.5, 0.75)]
TABLE = clip(81, EyeL={U: keyed(*[(10 * i, u) for i, (u, _) in enumerate(CELLS)]), V: keyed(*[(10 * i, v) for i, (_, v) in enumerate(CELLS)])})


@pytest.fixture(autouse=True)
def a_pokemon(monkeypatch):
    monkeypatch.setattr(char2glb, 'CURRENT_PACK', 'pm0025_00')


def material(k, name='EyeL', **switches):
    return dict(name=name, switches=switches, colors={}, wraps={'Col0Tex': MIRROR_U}, values=dict(
        ColorUVScaleU=k['scale'][0], ColorUVScaleV=k['scale'][1], ColorUVTranslateU=k['t'][0], ColorUVTranslateV=k['t'][1],
        ColorBaseU=k['base'][0], ColorBaseV=k['base'][1]))


def places(k, step=(0.0, 0.0), raw=None):
    """The written coordinates of a part's corners, moved by `step` (glTF's own, as the game adds it)."""
    (u0, u1), (v0, v1) = raw or k['raw']
    mat = material(k)
    uv = char2glb.written_uv([(u0, v0), (u1, v0), (u0, v1), (u1, v1)], k['scale'], char2glb.file_rest(mat), True)
    return [(u + step[0], v + step[1]) for u, v in uv]


def cell(k, step=(0.0, 0.0), raw=None):
    """(column, row) of the sheet the part reads, both from 1, the row from the top."""
    at = places(k, step, raw)
    u, v = (sum(p[i] for p in at) / len(at) for i in (0, 1))
    return int((1.0 - abs((u * 0.5 % 1.0) * 2.0 - 1.0)) * 2) + 1, int(v % 1.0 * 4) + 1


def folded(k, raw=None):
    return [1.0 - abs((u * 0.5 % 1.0) * 2.0 - 1.0) for u, _ in places(k, raw=raw)]


def step(k, value):
    du, dv = eye_steps.face_shift(value, k['t'], k['scale'])
    return (du, -dv)


def test_1_pikachu_s_table_reads_the_eight_cells_in_order():
    assert [cell(PIKACHU, step(PIKACHU, at)) for at in CELLS] == [(c, r) for c in (1, 2) for r in (1, 2, 3, 4)]


def block(clips, k, names=('EyeL', 'Mouth'), **more):
    return lg_motion.faces([material(k, n) for n in names], motion(**more), clips, True)[0]


def test_2_the_blink_is_the_shut_cell_and_then_the_half_shut_one():
    got = block({}, PIKACHU, machines=dict(eye01=machine('eye01')), tables=dict(eye01=TABLE))
    assert got['blink'] == [[0.0, 0.5, 2], [0.0, 0.25, 1]]
    assert [cell(PIKACHU, b[:2]) for b in got['blink']] == [(1, 3), (1, 2)]


def test_3_grimer_rests_on_the_first_column():
    assert max(folded(GRIMER)) <= 0.5 and cell(GRIMER) == (1, 1)


def test_4_grimer_s_second_column_is_shown_the_way_round_it_is_drawn():
    at = [1.0 - abs(((u * 0.5) % 1.0) * 2.0 - 1.0) for u, _ in places(GRIMER, step(GRIMER, (0.5, 0.0)))]
    assert cell(GRIMER, step(GRIMER, (0.5, 0.0))) == (2, 1) and at[1] > at[0], at


def test_5_grimer_s_blink_reads_no_red():
    got = block({}, GRIMER, machines=dict(eye01=machine('eye01')), tables=dict(eye01=TABLE))
    assert [cell(GRIMER, b[:2]) for b in got['blink']] == [(1, 3), (1, 2)]


def test_6_koffing_s_two_eyes_read_the_first_column():
    k = dict(scale=(2.0, 1.0), t=(1.0, 0.0), base=(0.25, 0.0), raw=PIKACHU['raw'])
    for u in ((0.027, 0.214), (0.286, 0.473)):
        assert max(folded(k, (u, k['raw'][1]))) <= 0.5, u


def test_7_a_part_across_moltres_s_two_columns_folds_into_the_first():
    k = dict(scale=(2.0, 1.0), t=(1.0, 0.0), base=(-0.75, 0.0), raw=((0.024, 0.476), PIKACHU['raw'][1]))
    assert max(folded(k)) <= 0.5, folded(k)


def test_8_blastoise_s_half_cell_stays_held():
    k = dict(scale=(2.0, 1.0), t=(1.75, 0.0), base=(0.25, 0.0), raw=((0.756, 0.994), PIKACHU['raw'][1]))
    for u in ((0.756, 0.994), (1.006, 1.243)):
        assert max(folded(k, (u, k['raw'][1]))) <= 0.5, u


def test_9_a_motion_s_track_steps_down_the_rows():
    hit = clip(EyeL={U: fixed(1.0), V: keyed((0, 0.75), (15, 0.5), (17, 0.25), (20, 0.0))})
    got = block({'Hurt': hit}, PIKACHU)
    assert got['clips']['Hurt']['tracks']['EyeL'] == [[0, 0.0, 0.75], [15, 0.0, 0.5], [17, 0.0, 0.25], [20, 0.0, 0.0]]


def test_10_the_cry_s_mouth_is_the_open_mouth():
    table = clip(81, Mouth={U: fixed(1.0), V: keyed((0, 0.0), (10, 0.25), (20, 0.5))})
    got = block({}, PIKACHU, machines=dict(mouth01=machine('mouth01')), tables=dict(mouth01=table))
    assert got['expressions']['mouth']['2'] == [0.0, 0.25] and cell(PIKACHU, (0.0, 0.25)) == (1, 2)


def test_11_the_sleeping_eye_is_the_shut_cell():
    du, dv = char2glb.closed_step(material(PIKACHU), (1.0, 0.5))
    assert [du, -dv] == [0.0, 0.5]


def test_12_every_open_cell_of_an_eye_laid_once_gets_its_iris(tmp_path):
    from PIL import Image
    w, h = 128, 256
    col = np.full((h, w, 4), 200, np.uint8)
    col[..., 3] = 255
    holes = [(c, r) for c, r in ((0, 0), (0, 1), (1, 0), (0, 2))]      # table frames 0, 10, 40, 20
    for c, r in holes:
        col[r * 64 + 20:r * 64 + 44, c * 64 + 20:c * 64 + 44, 3] = 0
    Image.fromarray(col).save(tmp_path / 'eye.png')
    iris = np.zeros((64, 64, 4), np.uint8)
    iris[...] = (10, 20, 250, 255)
    Image.fromarray(iris).save(tmp_path / 'iris.png')
    k = dict(GRIMER, raw=((0.010, 0.490), (2.755, 2.995)))
    mat = material(k, Layer1Enable=True, SwitchPriority=True)
    offsets = [eye_steps.face_shift(at, k['t'], k['scale']) for at in CELLS]
    (u0, u1), (v0, v1) = k['raw']
    name = char2glb.eye_layered(str(tmp_path), 'eye', 'iris', mat, [(u0, v0), (u1, v0), (u0, v1), (u1, v1)], True,
                                char2glb.file_rest(mat), steps=offsets)
    out = np.asarray(Image.open(tmp_path / (name + '.png')).convert('RGBA'))
    for c, r in holes:
        assert tuple(out[r * 64 + 32, c * 64 + 32]) == (10, 20, 250, 255), (c, r, out[r * 64 + 32, c * 64 + 32])


def test_13_no_written_cell_reads_red_and_the_one_cell_nobody_asks_for_is_all_that_does():
    sheet = np.full((256, 128, 3), 128, np.uint8)
    sheet[192:, 64:] = (255, 0, 0)
    for k in (PIKACHU, GRIMER):
        seven = clip(81, EyeL=TABLE['mats']['EyeL'])
        got = block({'Attack': clip(81, EyeL={U: keyed((0, 1.0), (10, 0.5)), V: keyed((0, 0.25), (10, 0.5))})}, k,
                    machines=dict(eye01=machine('eye01')), tables=dict(eye01=seven))
        asked = [b[:2] for b in got['blink']] + list(got['expressions']['eye'].values())
        asked += [key[1:] for key in got['clips']['Attack']['tracks']['EyeL']] + [[0.0, 0.0]]
        uv = places(k)
        read = lambda s: face_filler.share(sheet, uv, [0, 1, 2, 2, 1, 3], MIRROR_U, s)
        assert max(read(s) for s in asked) == 0.0, asked
        assert read(step(k, CELLS[7])) == 1.0 and all(read(step(k, at)) == 0.0 for at in CELLS[:7])


def test_14_a_person_s_step_is_what_it_is(monkeypatch):
    monkeypatch.setattr(char2glb, 'CURRENT_PACK', 'tr0001_00')
    mat = material(dict(scale=(1.0, 1.0), t=(0.0, 0.0), base=(0.0, 0.0)), 'eye')
    assert char2glb.closed_step(mat, (0.0, 0.5)) == (0.0, 0.5)
