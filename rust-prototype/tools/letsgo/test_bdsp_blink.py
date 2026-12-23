"""BD-26: a Brilliant Diamond Pokemon blinks as the game's other Pokemon do: the shut cell its own eye01 clip shows is written as the UV step the
game reads (src/models.rs eye_closed). Made-up clips."""
import bdsp_eyes as ey
import bdsp_reader as br
import bdsp_unity as bu
from test_bdsp_reader import bc, material, prefab, tiny_png


class Eye:
    """A clip as bdsp_clips.Clip answers: its sample times and every node's local position at one."""
    def __init__(self, node, ys):
        self.node, self.ys = node, ys

    def times(self):
        return list(range(len(self.ys)))

    def sample(self, t):
        return {self.node: {'pos': (0.0, self.ys[t], 0.0)}}


CELLS = [0.0] * 10 + [0.00186] + [0.0025] * 9 + [0.00436] + [0.005] * 9 + [0.0075] * 10
ANIM = {'ColorUVTranslate': (7, (0.0, 0.0), (0.0, 0.0, 0.0), 0)}
REST = {'ColorUVTranslate': (0.0, 0.0)}


def test_an_eye_material_s_shut_translate_is_read_from_eye01():
    assert bu.material_blink(ANIM, Eye(7, CELLS), REST) == {'ColorUVTranslate': (0.0, 0.5)}
    # a second translate is read at the colour's shut frame, whatever its own holds are
    two = dict(ANIM, Layer1UVTranslate=(9, (0.0, 0.0), (0.0, 0.0, 0.0), 0))

    class Both(Eye):
        def sample(self, t):
            return {7: {'pos': (0.0, CELLS[t], 0.0)}, 9: {'pos': (0.0, -0.0001 if t > 20 else 0.0, 0.0)}}
    shut = bu.material_blink(two, Both(7, CELLS), dict(REST, Layer1UVTranslate=(0.0, 0.0)))
    assert shut['ColorUVTranslate'] == (0.0, 0.5) and shut['Layer1UVTranslate'][1] < 0


def test_no_eye_clip_or_an_unmoved_node_gives_no_blink():
    assert bu.material_blink(ANIM, None, REST) is None
    assert bu.material_blink(ANIM, Eye(8, CELLS), REST) is None
    assert bu.material_blink({}, Eye(7, CELLS), {}) is None
    assert bu.material_blink(ANIM, Eye(7, [0.0] * 30), REST) is None


def test_a_closed_eye_step_is_written_into_the_material_s_extras():
    sk = br.Skeleton(prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
    mesh = dict(name='Body', pos=[(0, 0, 0), (1, 0, 0), (0, 1, 0)], nrm=[(0, 0, 1)] * 3, uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3,
                weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[[[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]],
                prims=[([(0, 1, 2)], 0), ([(0, 2, 1)], 1)], hidden=False)
    eye = dict(material('Eye', tiny_png(), (br.GL_CLAMP, br.GL_REPEAT)), eye_closed=(0.0, -0.5))
    data, _ = br.write_model(sk, [mesh], [eye, material('Body', tiny_png(1), (br.GL_CLAMP, br.GL_CLAMP))], {})
    mats = br.parse_glb(data)[0]['materials']
    assert mats[0]['extras']['lg']['eye_closed'] == [0.0, -0.5] and 'eye_closed' not in mats[1]['extras']['lg']


def run_material(monkeypatch, layered):
    """bdsp_unity._material to its end on a made-up eye sheet (two columns, four rows of one colour each), with or without the layer."""
    from types import SimpleNamespace as NS
    from PIL import Image
    sheet = Image.new('RGBA', (8, 16))
    for y in range(16):
        for x in range(8):
            sheet.putpixel((x, y), (60 * (y // 4), 0, 0, 255))
    tex = NS(m_Name='sheet', m_TextureSettings=NS(m_WrapU=0, m_WrapV=0, m_FilterMode=1))
    te = dict(m_Scale=dict(x=1.0, y=1.0), m_Offset=dict(x=0.0, y=0.0), m_Texture=dict(m_PathID=1, m_FileID=0))
    floats = dict(_ColorBaseU=0.0, _ColorBaseV=0.0, _Layer1BaseU=0.0, _Layer1BaseV=0.0, _ColorMapUvIndex=0.0, _CullMode=2.0, _ConstantAlpha=1.0,
                  _Layer1Enable=float(layered), _Layer1UvIndex=0.0, _LayerCalcMulti=0.0, _L1AddColor0Val=0.0, _SwitchPriority=1.0,
                  _Layer1OverLerpValue=0.0, _SrcBlend=1.0, _DstBlend=0.0, _BlendMode=0.0)
    mt = dict(m_Name='Eye', m_ShaderKeywords='USE_LAYER1' if layered else '', m_CustomRenderQueue=2000,
              m_SavedProperties=dict(m_TexEnvs=[('_Col0Tex', te)], m_Floats=list(floats.items()), m_Colors=[]))
    mo = NS(assets_file=NS(name='cab-a'), path_id=5)
    B = NS(ref=lambda owner, ref: mo, typetree=lambda o: mt)
    monkeypatch.setattr(bu, '_read_tex', lambda *a: (tex, sheet, te))
    monkeypatch.setattr(bu, 'shader_of', lambda *a: NS(name=ey.ANALYSED_SHADER, floats={}, colours={'_L1ConstantColor0': (1, 1, 1, 1)}))
    monkeypatch.setattr(bu.bs, 'pictures_wanted', lambda: ('_Col0Tex',))
    ctx = dict(cn={('cab-a', 5): ANIM}, idle0={}, shaders={}, eye=Eye(7, CELLS))
    report = []
    # one triangle over the top left cell (Unity v up: 0.75 to 1)
    out, uvs = bu._material(B, None, None, {}, report, 'Face', ctx, [(0.0, 0.8), (0.4, 0.8), (0.0, 0.95)], None, [(0, 1, 2)])
    return out, uvs, report[-1]


def test_a_sheet_eye_s_material_runs_to_its_end_with_the_step_two_cells_away(monkeypatch):
    out, uvs, rec = run_material(monkeypatch, layered=False)
    assert out['eye_closed'] == (0.0, -0.5) and rec['blink'] == [0.0, -0.5]
    assert all(v < 0.25 for _, v in uvs)      # the open cell is where it was


def test_a_baked_eye_s_material_runs_to_its_end_holding_both_cells(monkeypatch):
    import io
    from PIL import Image
    out, uvs, rec = run_material(monkeypatch, layered=True)
    du, dv = out['eye_closed']
    img = Image.open(io.BytesIO(out['png'])).convert('RGBA')
    u, v = uvs[0]
    at = lambda v_: img.getpixel((0, int(v_ * img.size[1])))[0]
    assert du == 0.0 and at(v) == 0 and at(v + dv) == 120      # the open cell's colour, the shut one's two rows of the sheet away


def test_an_eye_resting_on_the_shut_cell_is_given_no_key_so_no_blink_opens_it():
    assert bu.material_blink(ANIM, Eye(7, CELLS), {'ColorUVTranslate': (0.0, 0.5)}) is None
