"""Brilliant Diamond's block `lg_faces` (bdsp_faces), on made-up clips and sheets. Run: python -m pytest tools/letsgo/test_bdsp_faces.py"""
import io
from PIL import Image
import bdsp_eyes as ey
import bdsp_faces
import bdsp_reader as br
import bdsp_unity as bu
from test_bdsp_blink import ANIM, CELLS, Eye
from test_bdsp_reader import material, prefab, tiny_png


class Held(Eye):
    rate = 30.0


HOLDS = Held(7, [0.0] * 10 + [0.0025] * 10 + [0.005] * 10)


def test_a_clip_s_node_is_written_as_the_cells_it_steps_through():
    v = bdsp_faces.values(ANIM['ColorUVTranslate'], {'Hurt': HOLDS}, HOLDS, None, {})
    shifts = {k: ey.closed_step((0.0, 0.0), at) or (0.0, 0.0) for k, at in bdsp_faces.wanted(v).items()}
    part = bdsp_faces.face((0.0, 0.0), (1.0, 1.0), v, shifts)
    assert part['tracks'] == {'Hurt': dict(frames=30, fps=30, keys=[[0, 0.0, 0.0], [10, 0.0, -0.25], [20, 0.0, -0.5]])}
    # eye01's holds: open, half shut, shut; the rest is the first hold's cell
    assert part['blink'] == [[0.0, -0.5, 2], [0.0, -0.25, 1]]
    assert part['eye'] == {'1': [0.0, 0.0], '2': [0.0, -0.25], '3': [0.0, -0.5]} and part['mouth'] == {}


def test_the_block_lists_the_clips_that_move_a_face():
    moving = bdsp_faces.values(ANIM['ColorUVTranslate'], {'Hurt': HOLDS, 'Faint': HOLDS, 'Idle': Held(7, [0.0] * 30)}, HOLDS, None, {})
    shifts = {k: ey.closed_step((0.0, 0.0), at) or (0.0, 0.0) for k, at in bdsp_faces.wanted(moving).items()}
    got = bdsp_faces.block({'Eye': bdsp_faces.face((0.0, 0.0), (1.0, 1.0), moving, shifts)})
    assert got['version'] == 1 and sorted(got['clips']) == ['Faint', 'Hurt'] and got['parts'] == {'Eye': dict(rest=[0.0, 0.0], scale=[1.0, 1.0])}
    assert got['blink'] == [[0.0, -0.5, 2], [0.0, -0.25, 1]] and got['expressions'] == {'eye': {'1': [0.0, 0.0], '2': [0.0, -0.25], '3': [0.0, -0.5]}}
    assert bdsp_faces.block({}) is None
    parts = [dict(face=got_part) for got_part in [bdsp_faces.face((0.0, 0.0), (1.0, 1.0), moving, shifts)]]
    assert bu.face_clips(parts + [dict()]) == 2


def test_a_kind_with_no_numbered_mouth_takes_the_mouth_its_roar_holds_longest():
    """These packs hold no mouth01: the mouth a cry shows is the cell the kind's own roar clip holds longest, away from rest."""
    roar = Held(7, [0.0] * 5 + [0.0025] * 3 + [0.005] * 10 + [0.0] * 20)

    def part(mouth, roar):
        v = bdsp_faces.values(ANIM['ColorUVTranslate'], {}, HOLDS, mouth, {}, roar)
        shifts = {k: ey.closed_step((0.0, 0.0), at) or (0.0, 0.0) for k, at in bdsp_faces.wanted(v).items()}
        return bdsp_faces.face((0.0, 0.0), (1.0, 1.0), v, shifts)
    assert part(None, roar)['mouth'] == {'1': [0.0, 0.0], '2': [0.0, -0.5]}
    assert part(HOLDS, roar)['mouth'] == {'1': [0.0, 0.0], '2': [0.0, -0.25], '3': [0.0, -0.5]}, 'numbered mouths stand'
    assert part(None, Held(7, [0.0] * 30))['mouth'] == {}, 'a roar that keeps it shut'
    assert part(None, None)['mouth'] == {}
    assert part(None, roar)['tracks'] == {}, 'the roar is no motion the game plays'
    brief = bdsp_faces.values(ANIM['ColorUVTranslate'], {}, None, None, {}, Held(7, [0.0] * 5 + [0.0025] + [0.005] * 10))
    assert len(bdsp_faces.wanted(brief)) == 2, 'a step of one frame asks no cell of its own'


def test_cells_are_stacked_one_row_each():
    pics = [ey.Pic('e', 2, 2, [(n, 0, 0, 255)] * 4, (1, 1), 1) for n in range(3)]
    pic, steps = ey.stack_rows(pics)
    assert (pic.W, pic.H) == (2, 3 * 2 + 2 * ey.GUTTER) and [round(s[1] * pic.H) for s in steps] == [0, 6, 12]
    assert ey.stack_cells(pics[0], pics[1])[0].H == 2 * 2 + ey.GUTTER


def run(monkeypatch, layered, eye=True):
    """bdsp_unity._material on the blink test's made-up sheet, with a clip that shows the fourth cell."""
    import test_bdsp_blink as tb
    real = bu._material

    def with_clips(B, owner, ref, cache, report, renderer, ctx, *a):
        ctx = dict(ctx, eye=Held(7, CELLS) if eye else None, mouth=None, clips={'Hurt': Held(7, [0.0075] * 10)})
        return real(B, owner, ref, cache, report, renderer, ctx, *a)
    monkeypatch.setattr(bu, '_material', with_clips)
    return tb.run_material(monkeypatch, layered)


def test_a_baked_eye_holds_every_cell_its_motions_ask_for(monkeypatch):
    out, uvs, _ = run(monkeypatch, layered=True)
    img = Image.open(io.BytesIO(out['png'])).convert('RGBA')
    at = lambda dv: img.getpixel((0, int((uvs[0][1] + dv) * img.size[1])))[0]
    hurt = out['face']['tracks']['Hurt']['keys']
    assert at(0.0) == 0 and at(out['eye_closed'][1]) == 120
    # a translate up in Unity's v reads the row above, round the sheet: +0.25 the fourth row, +0.75 the second
    assert len(hurt) == 1 and at(hurt[0][2]) == 60
    assert at(out['face']['blink'][1][1]) == 180


def test_a_sheet_eye_s_block_shifts_by_the_plain_difference(monkeypatch):
    out, _, _ = run(monkeypatch, layered=False)
    assert out['face']['tracks']['Hurt']['keys'] == [[0, 0.0, -0.75]]
    assert out['face']['rest'] == [0.0, 0.0] and out['face']['eye']['1'] == [0.0, 0.0]      # it rests on eye01's first hold


def test_a_kind_with_no_eye_clip_has_no_face(monkeypatch):
    out, _, _ = run(monkeypatch, layered=False, eye=False)
    assert 'face' not in out and 'eye_closed' not in out


def test_the_block_is_written_into_the_model_s_scene():
    sk = br.Skeleton(prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
    mesh = dict(name='Body', pos=[(0, 0, 0), (1, 0, 0), (0, 1, 0)], nrm=[(0, 0, 1)] * 3, uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3,
                weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[[[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]],
                prims=[([(0, 1, 2)], 0)], hidden=False)
    part = dict(rest=[0.0, 0.0], scale=[1.0, 1.0], tracks={}, blink=[[0.0, -0.5, 2]], eye={}, mouth={})
    eye = dict(material('Eye', tiny_png(), (br.GL_CLAMP, br.GL_REPEAT)), face=part)
    data, _ = br.write_model(sk, [mesh], [eye], {})
    faces = br.parse_glb(data)[0]['scenes'][0]['extras']['lg_faces']
    assert faces['blink'] == [[0.0, -0.5, 2]] and list(faces['parts']) == ['Eye']


# The layer's node of TREECKO's eye (CusAnimMat_LEye_UV_Layer1UVTranslate), as a clip keys it: aside for ten frames, then back.
ASIDE = Held(8, [0.0] * 10 + [0.0005] * 10 + [0.0] * 10)


def test_treecko_s_iris_moves_in_its_attack_and_not_at_rest():
    v = bdsp_faces.values((8, (0.0, 0.0), [0.0] * 3, 'Layer1UVTranslate'), {'Attack': ASIDE, 'Idle': Held(8, [0.0] * 30)}, None, None, {})
    got = bdsp_faces.iris_clips(v, (0.0, 0.0))
    assert list(got) == ['Attack'] and got['Attack']['fps'] == 30
    moved = bdsp_faces.layer_shift((0.0, 0.0), v['tracks']['Attack'][10])
    assert moved != [0.0, 0.0] and got['Attack']['keys'] == [[0, 0.0, 0.0], [10, moved[0], -moved[1]], [20, 0.0, 0.0]]


def test_the_iris_record_lays_the_game_s_compose_over_the_baked_cells():
    # covering: a raw (u, v) to the baked picture's glTF (u, v) is (au * u + bu, av * v + bv), V down (bdsp_eyes.baked_uv)
    got = bdsp_faces.iris_record((0.5, 0.25, -0.5, 0.75), [(0.0, 0.0), (1.0, 0.5)], layer_scale=(2.0, 2.0), layer_at=(0.1, 0.2),
                                 layer_wrap=(1, 2), under=False, lerp=0.8, tint=(1.0, 0.5, 0.25),
                                 rows=[(0, (0.1, 0.2)), (36, (0.1, 0.45))], row_h=32)
    assert got['scale'] == [0.5, 0.5] and got['written'] == [0.25, 0.25] and got['range'] == [0.0, 0.0, 1.0, 0.5]
    assert got['rows'] == [[0, 0.0, 0.0], [36, 0.0, 0.25]] and got['row_h'] == 32 and got['flip_v'] is True
    assert got['layer_scale'] == [2.0, 2.0] and got['layer_translate'] == [0.1, 0.2] and got['wrap'] == [1, 1] and got['layer_wrap'] == [1, 2]
    assert got['under'] is False and got['lerp'] == 0.8 and got['tint'] == [1.0, 0.5, 0.25] and got['add'] == [0.0, 0.0, 0.0]


def test_a_mouth_that_only_its_roar_moves_is_read_too():
    """A kind whose pack holds neither eye01 nor mouth01 can still open its mouth: the roar's cell and its motions' own."""
    roar_alone = dict(eye=None, mouth=None, roar=object())
    assert bu.reads_face('pm0302_00_00-Mouth', roar_alone)
    assert not bu.reads_face('pm0302_00_00-Eye', roar_alone), 'an eye takes nothing from the roar'
    assert bu.reads_face('Eye', dict(eye=object(), mouth=None))
    assert not bu.reads_face('Mouth', dict(eye=None, mouth=None, roar=None))
