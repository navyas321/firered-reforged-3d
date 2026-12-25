"""0.18.0, the Brilliant Diamond importer starts: the reader's rules on tiny made-up inputs. No game file, no Unity package, no
numpy is needed (the reader is the standard library). The checks that need Brilliant Diamond's own files are listed in
design 0.18.0-bd-importer-start.md section 4 and are not here.
Run: python -m pytest tools/letsgo/test_bdsp_reader.py (or run the file)."""
import math
import os
import struct
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_clips as bc
import bdsp_eyes as ey
import bdsp_reader as br

FLT_MAX = 3.4028234663852886e38


# ---- builders of made-up clips ----

def words(*parts):
    """A streamed blob: frames of (time, [(curve, a, b, c, d), ...])."""
    out = []
    for t, keys in parts:
        out += [struct.unpack('<I', struct.pack('<f', t))[0], len(keys)]
        for c, a, b, cc, d in keys:
            out += [c] + [struct.unpack('<I', struct.pack('<f', x))[0] for x in (a, b, cc, d)]
    return out


def binding(path, attribute, type_id=4):
    return dict(path=path, attribute=attribute, typeID=type_id)


def clip_tt(name, bindings, streamed=(), ns=0, dense=(), nd=0, frames=0, d_rate=30.0, const=(), stop=1.0, rate=30.0, loop=False):
    return {
        'm_Name': name, 'm_SampleRate': rate,
        'm_MuscleClip': {
            'm_StartTime': 0.0, 'm_StopTime': stop, 'm_LoopTime': loop,
            'm_Clip': {'data': {
                'm_StreamedClip': {'data': list(streamed), 'curveCount': ns},
                'm_DenseClip': {'m_FrameCount': frames, 'm_CurveCount': nd, 'm_SampleRate': d_rate, 'm_BeginTime': 0.0, 'm_SampleArray': list(dense)},
                'm_ConstantClip': {'data': list(const)}}}},
        'm_ClipBindingConstant': {'genericBindings': list(bindings)},
    }


def rotate(q, v):
    """v turned by the unit quaternion q (x, y, z, w)."""
    x, y, z, w = q
    r = bc.qmul(bc.qmul(q, (v[0], v[1], v[2], 0.0)), (-x, -y, -z, w))
    return r[:3]


def close(a, b, tol=1e-6):
    return all(abs(x - y) < tol for x, y in zip(a, b))


# ---- the clip decoder ----

def test_a_clip_reads_its_three_stores_in_the_games_curve_order():
    """BD-3: streamed curves first, then dense, then constant; one position binding spans one curve of each."""
    blob = words((-FLT_MAX, [(0, 0, 0, 0, 5.0)]), (0.0, [(0, 0, 0, 2.0, 5.0)]), (float('inf'), []))   # x = 5 + 2t from t = 0
    dense = [10.0, 20.0, 30.0]                                # y at frames 0, 1, 2 (30 per second)
    tt = clip_tt('pm0152_00_00_fi20_walk01', [binding(77, 1)], streamed=blob, ns=1, dense=dense, nd=1, frames=3, const=[7.0], stop=2 / 30.0)
    c = bc.Clip(tt)
    assert (c.ns, c.nd, c.nc, c.curves) == (1, 1, 1, 3)
    p0, p1 = c.sample(0.0)[77]['pos'], c.sample(1 / 30.0)[77]['pos']
    assert close(p0, (5.0, 10.0, 7.0)) and close(p1, (5.0 + 2.0 / 30.0, 20.0, 7.0))
    assert close(c.sample(0.5 / 30.0)[77]['pos'], (5.0 + 1.0 / 30.0, 15.0, 7.0)), 'the dense store is linear between samples'
    assert close(c.sample(-1.0)[77]['pos'], (5.0, 10.0, 7.0)), 'before the first frame: the -FLT_MAX key holds the first value'
    assert c.frame_count == 3 and abs(c.times()[-1] - 2 / 30.0) < 1e-9


def test_a_streamed_curve_is_a_cubic_per_key_and_runs_to_the_next_key():
    # key 0 at t = 0: v = t^3 ; key 1 at t = 1: v = 1 (constant)
    blob = words((-FLT_MAX, [(0, 0, 0, 0, 0.0)]), (0.0, [(0, 1.0, 0, 0, 0.0)]), (1.0, [(0, 0, 0, 0, 1.0)]), (float('inf'), []))
    c = bc.Clip(clip_tt('x', [binding(1, 3)], streamed=blob, ns=1, const=[1.0, 1.0], stop=2.0))
    assert abs(c.value(0, 0.5) - 0.125) < 1e-6 and abs(c.value(0, 1.5) - 1.0) < 1e-6


def test_a_blob_that_does_not_walk_to_its_end_is_refused():
    bad = words((-FLT_MAX, [(0, 0, 0, 0, 1.0)]))[:-2]
    for blob in (bad, words((-FLT_MAX, [(0, 0, 0, 0, 1.0)])) + [123]):
        try:
            bc.walk_streamed(blob)
        except bc.ClipError:
            continue
        raise AssertionError('a broken blob was accepted')
    try:
        bc.Clip(clip_tt('x', [binding(1, 1)], const=[1.0, 2.0]))     # a position binding needs three curves
    except bc.ClipError:
        pass
    else:
        raise AssertionError('bindings that do not match the stores were accepted')


def test_non_transform_bindings_take_one_curve_and_are_not_sampled():
    """The facts: one clip of kind 319 binds a renderer's material (class 25)."""
    c = bc.Clip(clip_tt('x', [binding(5, 1), binding(9, 5, type_id=25)], const=[1, 2, 3, 0.5]))
    assert set(c.sample(0.0)) == {5} and c.curves == 4


def test_euler_angles_are_applied_x_first_then_y_then_z():
    """BD-4. A real-file check repeats the six-order study; this holds the rule as written."""
    q = bc.euler_quat((90.0, 90.0, 0.0))
    assert close(rotate(q, (0, 0, 1)), (0, -1, 0), 1e-9), 'x 90 turns +z to -y and y 90 leaves -y alone'
    assert close(rotate(bc.euler_quat((90.0, 90.0, 0.0), 'yxz'), (0, 0, 1)), (1, 0, 0), 1e-9)
    assert abs(sum(v * v for v in q) - 1.0) < 1e-12


def test_the_handed_turn_keeps_every_rotation_a_rotation():
    """BD-2: turning a vector in Unity space then mirroring equals mirroring then turning by the mirrored quaternion."""
    for q in (bc.euler_quat((30.0, 50.0, 70.0)), bc.euler_quat((-120.0, 10.0, 5.0))):
        v = (0.3, -0.7, 0.4)
        assert close(bc.conv_pos(rotate(q, v)), rotate(bc.conv_quat(q), bc.conv_pos(v)))
    assert br.convert_triangles([(0, 1, 2), (3, 4, 5)]) == [(0, 2, 1), (3, 5, 4)]
    assert br.convert_vertex((1.0, 2.0, 3.0)) == (-1.0, 2.0, 3.0)


# ---- the nine clips ----

def test_a_clip_is_named_by_its_code_and_the_nine_roles_take_the_first_present_code():
    assert bc.clip_code('pm0152_00_00_ba10_waitA01') == 'ba10_waitA01'
    assert bc.clip_code('pm0003_01_00_fi21_run01') == 'fi21_run01'
    assert bc.clip_code('pm0152_00_eye01') == 'eye01'
    assert bc.ROLE_NAMES == ('Idle', 'Walk', 'Run', 'Attack', 'Special', 'Hurt', 'Faint', 'Land', 'FieldIdle')
    have = {c: object() for c in ('ba10_waitA01', 'fi20_walk01', 'fi21_run01', 'ba21_tokusyu01', 'ba30_damageS01', 'ba01_land01', 'kw01_wait01')}
    chosen, missing = bc.pick_roles(have)
    assert chosen['Attack'][0] == 'ba21_tokusyu01', 'no physical attack: the special one stands in'
    assert chosen['Land'][0] == 'ba01_land01' and chosen['FieldIdle'][0] == 'kw01_wait01'
    assert missing == ['Faint'], 'the 16 kinds without ba41_down are reported, not refused'
    assert all(r in chosen for r in bc.REQUIRED)


# ---- which bundles hold a kind ----

def test_a_kind_is_read_from_the_bundles_its_table_row_names():
    n = br.bundle_names('pm0152_00_00')
    assert n['battle'] == 'battle/pm0152_00_00' and n['common_shape'] == 'common/pm0152_00'
    assert n['common_colour'] == 'common/pm0152_00_00' and n['battle_clips'] == 'battle/animations/pm0152_00'
    assert br.bundle_names('pm0003_01_01')['common_colour'] == 'common/pm0003_01_01', 'the female shiny keeps its own name'
    for bad in ('ob1010_00', 'pm152_00_00', ''):
        try:
            br.bundle_names(bad)
        except ValueError:
            continue
        raise AssertionError(bad)


def test_the_plain_row_of_a_kind_is_form_0_not_shiny_lowest_sex():
    cat = [dict(MonsNo=3, FormNo=0, Sex=1, Rare=0, AssetBundleName='pm0003_01_00'),   # female
           dict(MonsNo=3, FormNo=0, Sex=0, Rare=0, AssetBundleName='pm0003_00_00'),   # male
           dict(MonsNo=3, FormNo=0, Sex=0, Rare=1, AssetBundleName='pm0003_00_01'),   # shiny
           dict(MonsNo=201, FormNo=5, Sex=2, Rare=0, AssetBundleName='pm0201_05_00'),  # form
           dict(MonsNo=201, FormNo=0, Sex=2, Rare=0, AssetBundleName='pm0201_00_00'),
           dict(MonsNo=494, FormNo=0, Sex=0, Rare=0, AssetBundleName='ob1010_00')]
    rows = br.choose_rows(cat)
    assert sorted(rows) == [3, 201]
    assert rows[3]['AssetBundleName'] == 'pm0003_00_00' and rows[201]['AssetBundleName'] == 'pm0201_00_00'
    assert sorted(br.choose_rows(cat, {3})) == [3]


# ---- the whole file, from a made-up prefab ----

def tiny_png(seed=0):
    """A real 1 x 1 RGBA picture (mips.picture decodes it); another `seed`, another colour."""
    raw = b'\x00' + bytes([200 - seed % 150, 30 + seed // 150, 30, 255])
    def chunk(t, d):
        return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 1, 1, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')


SHADER = 'Mitake/MitakeStandardBumpShader'
COLOURS = {'_ConstantColorSd0': (0.0, 0.0, 0.0, 1.0), '_RimColor': (1.0, 1.0, 1.0, 1.0)}     # the shader's own defaults


def material(name, png, wrap, alpha='OPAQUE', blend=None, alpha_factor=1.0, double=False):
    """A material as bdsp_unity._material hands it over."""
    return dict(name=name, png=png, wrap=wrap, double=double, alpha=alpha, blend=blend, alpha_factor=alpha_factor, shader=SHADER,
                colours=dict(COLOURS), shade_pngs={})


def prefab():
    """root > Origin (scale 1.75, the battle scale) > Waist; and CusAnimMat_Eye (a material node, outside Origin)."""
    return {
        1: dict(name='pm9999_00_00', parent=None, t=(0, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1), children=[2, 5]),
        2: dict(name='Origin', parent=1, t=(0, 0, 0), q=(0, 0, 0, 1), s=(1.75, 1.75, 1.75), children=[3]),
        3: dict(name='Waist', parent=2, t=(0.5, 1.0, 0.0), q=(0, 0, 0, 1), s=(1, 1, 1), children=[]),
        5: dict(name='CusAnimMat_Eye', parent=1, t=(0, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1), children=[]),
    }


def walk_clip():
    """Origin travels +z 2 m in one second and Waist turns 90 degrees about x (Euler); scale of Origin is 1."""
    h_origin, h_waist, h_mat = bc.crc_path('Origin'), bc.crc_path('Origin/Waist'), bc.crc_path('CusAnimMat_Eye')
    blob = words((-FLT_MAX, [(0, 0, 0, 0, 0.0), (1, 0, 0, 0, 0.0), (2, 0, 0, 0, 0.0), (3, 0, 0, 0, 0.0)]),
                 (0.0, [(0, 0, 0, 0, 0.0), (1, 0, 0, 0, 0.0), (2, 0, 0, 2.0, 0.0), (3, 0, 0, 90.0, 0.0)]), (float('inf'), []))
    binds = [binding(h_origin, 1), binding(h_waist, 4), binding(h_origin, 3), binding(h_mat, 1)]
    # curves 0-2 Origin position, 3-5 Waist Euler, 6-8 Origin scale, 9-11 the material node; the streamed store holds 0..3, the constant store the other eight
    return clip_tt('pm9999_00_00_fi20_walk01', binds, streamed=blob, ns=4, const=[0, 0, 1, 1, 1, 0, 0, 0], stop=1.0)


def test_a_made_up_kind_becomes_a_glb_that_reads_back():
    trs = prefab()
    sk = br.Skeleton(trs, clip_origin_scale=(1.0, 1.0, 1.0))
    assert sk.names == ['pm9999_00_00', 'Origin', 'Waist'], 'only the root and the Origin tree are bones; material nodes stay out'
    assert sk.origin_node == 1 and sk.node_of_hash[bc.crc_path('Origin/Waist')] == 2
    assert bc.crc_path('CusAnimMat_Eye') in sk.all_hashes and bc.crc_path('CusAnimMat_Eye') not in sk.node_of_hash
    nodes = sk.gltf_nodes()
    assert nodes[1]['scale'] == [1.0, 1.0, 1.0], 'BD-5: the rest scale is the clips\' (1), not the prefab\'s battle scale'
    assert nodes[2]['translation'] == [-0.5, 1.0, 0.0], 'x is mirrored'

    clip = bc.Clip(walk_clip())
    assert clip.unresolved(sk.all_hashes) == []
    ibm = [[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]   # Unity-space inverse bind of Waist
    tri = [(0, 1, 2)]
    mesh = dict(name='Body', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1, 0))],
                nrm=[br.convert_vertex((0, 0, 1))] * 3, uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3,
                weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[ibm], prims=[(br.convert_triangles(tri), 0)], hidden=False)
    mat = material('Body', tiny_png(), (br.GL_MIRROR, br.GL_REPEAT))
    data, report = br.write_model(sk, [mesh], [mat], {'Walk': ('fi20_walk01', clip)})
    j, blob = br.parse_glb(data)

    assert [n['name'] for n in j['nodes']][:3] == ['pm9999_00_00', 'Origin', 'Waist']
    assert j['skins'][0]['joints'] == [2] and len(j['skins']) == 1
    assert j['meshes'][0]['primitives'][0]['attributes'].keys() >= {'POSITION', 'NORMAL', 'TEXCOORD_0', 'JOINTS_0', 'WEIGHTS_0'}
    assert j['materials'][0]['pbrMetallicRoughness']['baseColorTexture']['index'] == 0
    assert j['samplers'][j['textures'][0]['sampler']]['wrapS'] == br.GL_MIRROR
    assert j['images'][0]['mimeType'] == 'image/ktx2', 'the picture is written as a KTX2 file with its chain'
    # every accessor lies inside its view, every view inside the binary chunk
    for a in j['accessors']:
        v = j['bufferViews'][a['bufferView']]
        width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}[a['type']]
        size = {5126: 4, 5125: 4, 5123: 2}[a['componentType']] * width * a['count']
        assert v['byteOffset'] + size <= len(blob) and size <= v['byteLength']
    # the winding was reversed once, the triangle indices are 0, 2, 1
    idx_acc = j['accessors'][j['meshes'][0]['primitives'][0]['indices']]
    v = j['bufferViews'][idx_acc['bufferView']]
    assert struct.unpack_from('<3I', blob, v['byteOffset']) == (0, 2, 1)
    # the inverse bind matrix has its translation x mirrored: column-major, element 12
    ib = j['accessors'][j['skins'][0]['inverseBindMatrices']]
    vb = j['bufferViews'][ib['bufferView']]
    m = struct.unpack_from('<16f', blob, vb['byteOffset'])
    assert abs(m[12] - 0.5) < 1e-6 and abs(m[13] + 1.0) < 1e-6

    # the clip: Origin walks in place (x and z at rest), Waist turns, the material node is not a channel
    anim = j['animations'][0]
    assert anim['name'] == 'Walk'
    paths = sorted((c['target']['node'], c['target']['path']) for c in anim['channels'])
    assert (1, 'translation') in paths and (2, 'rotation') in paths and all(n in (1, 2) for n, _ in paths)
    ch = next(c for c in anim['channels'] if c['target'] == dict(node=1, path='translation'))
    out = j['accessors'][anim['samplers'][ch['sampler']]['output']]
    vo = j['bufferViews'][out['bufferView']]
    flat = struct.unpack_from('<%df' % (3 * out['count']), blob, vo['byteOffset'])
    assert all(abs(flat[3 * i + 2]) < 1e-6 for i in range(out['count'])), 'the 2 m of travel in z is taken out (BD-6)'
    assert report['Walk']['frames'] == 31 and report['Walk']['unresolved'] == 0


def test_travel_speed_is_the_ground_distance_per_second_of_origin():
    clip = bc.Clip(walk_clip())
    assert abs(bc.travel_speed(clip, bc.crc_path('Origin')) - 2.0) < 1e-6
    assert bc.travel_speed(clip, bc.crc_path('Nowhere')) == 0.0


def test_a_prefab_without_an_origin_is_refused():
    trs = {1: dict(name='root', parent=None, t=(0, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1), children=[])}
    try:
        br.Skeleton(trs)
    except ValueError:
        return
    raise AssertionError('a prefab with no Origin was accepted')


def test_weights_are_four_and_sum_to_one():
    j, w = br.normalise_weights((3, 5), (0.5, 0.25))
    assert j == (3, 5, 0, 0) and abs(sum(w) - 1.0) < 1e-12 and w[0] == 2 * w[1]


def test_the_cli_reads_kind_lists():
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import bdsp_import
    assert bdsp_import.parse_kinds('152-154,248') == [152, 153, 154, 248]
    for bad in ('0-3', '490-494', '9-3'):
        try:
            bdsp_import.parse_kinds(bad)
        except ValueError:
            continue
        raise AssertionError(bad)


def test_the_recipe_is_on_and_names_what_it_adds():
    """The recipe row for the importer exists, is switched on (0.20.0), and Setup's and the README's words match it."""
    import scenery_kinds
    here = os.path.dirname(os.path.abspath(__file__))
    table = scenery_kinds.recipe_table()['recipes']
    row = next(r for r in table if r['group'] == 'bdsp_pokemon')
    assert row.get('enabled', True) is True and row['from'] == 'Brilliant Diamond' and row['stages'] == ['bdsp_import.py']
    readme = open(os.path.join(here, '..', '..', '..', 'README.md'), encoding='utf-8').read()
    # The README is put right by hand, on its own, when the release that takes both games is out: until then it names one.
    one_game = row['adds'].replace("and their own models of the seven balls", "and Brilliant Diamond's own models of the seven balls")
    assert (row['adds'] in readme or one_game in readme) and row['without'] in readme, "the README says what the file adds and what you see without it, in the recipe's words"


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
    print('ok')


def made_png(w, h, rgba):
    """A real w x h 8-bit RGBA PNG (every pixel `rgba`, or a function (x, y) -> rgba)."""
    import io
    from PIL import Image
    im = Image.new('RGBA', (w, h))
    im.putdata([rgba(x, y) if callable(rgba) else rgba for y in range(h) for x in range(w)])
    out = io.BytesIO()
    im.save(out, 'PNG')
    return out.getvalue()


def one_texture_glb(png, wrap=None, mats=1):
    sk = br.Skeleton(prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
    tri = br.convert_triangles([(0, 1, 2)])
    mesh = dict(name='Body', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1, 0))], nrm=[br.convert_vertex((0, 0, 1))] * 3,
                uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3, weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2],
                ibm=[[[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]], prims=[(tri, k) for k in range(mats)], hidden=False)
    wrap = wrap or (br.GL_REPEAT, br.GL_REPEAT)
    data, _ = br.write_model(sk, [mesh], [material('M%d' % k, png, wrap) for k in range(mats)], {'Walk': ('fi20_walk01', bc.Clip(walk_clip()))})
    return data


def image_bytes(data, n=0):
    j, blob = br.parse_glb(data)
    v = j['bufferViews'][j['images'][n]['bufferView']]
    return j, bytes(blob[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])


def test_a_picture_is_written_with_its_whole_mip_chain():
    """Brilliant Diamond's pictures, as Let's Go's: one KTX2 file with every level down to 1 x 1, so the game does not draw a far Pokemon from the full picture."""
    import mips
    data = one_texture_glb(made_png(16, 16, (10, 200, 30, 255)))
    j, img = image_bytes(data)
    assert j['images'][0]['mimeType'] == mips.MIME and mips.is_ktx2(img)
    levels = mips.levels_of(img)
    assert [lv.shape[:2] for lv in levels] == [(16, 16), (8, 8), (4, 4), (2, 2), (1, 1)]
    assert tuple(levels[0][3, 5]) == (10, 200, 30, 255) and tuple(levels[-1][0, 0]) == (10, 200, 30, 255), 'a flat picture stays that colour at every level'
    assert j['samplers'][0]['minFilter'] == 9987, 'and the sampler asks for the chain'


def test_two_samplers_one_picture_and_a_small_picture_has_one_level():
    import mips
    sk_png = made_png(16, 16, (1, 2, 3, 255))
    data = one_texture_glb(sk_png, mats=2)
    j, _ = image_bytes(data)
    assert len(j['images']) == 1, 'the same picture under two materials is one image'
    j, img = image_bytes(one_texture_glb(made_png(2, 2, (9, 9, 9, 255))))
    assert len(mips.levels_of(img)) == 1, 'under 4 x 4 there is no chain to make, and no failure'


def test_the_made_picture_is_the_same_bytes_each_time_and_a_clear_border_keeps_its_cover():
    import mips
    png = made_png(8, 8, lambda x, y: (200, 40, 40, 0) if x in (0, 7) or y in (0, 7) else (200, 40, 40, 255))
    a, b = image_bytes(one_texture_glb(png))[1], image_bytes(one_texture_glb(png))[1]
    assert a == b, 'the same bytes in two runs (the made files are the same whatever the number of workers)'
    levels = mips.levels_of(a)
    assert levels[0][0, 0][3] == 0 and levels[0][3, 3][3] == 255
    assert levels[-1][0, 0][3] > 0, 'the lowest level still shows the eye'


def test_a_blend_glTF_cannot_say_is_written_in_the_extras_and_the_constant_alpha_as_the_base_colour_alpha():
    sk = br.Skeleton(prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
    tri = [(0, 1, 2)]
    mesh = dict(name='Body', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1, 0))],
                nrm=[br.convert_vertex((0, 0, 1))] * 3, uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3,
                weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[[[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]],
                prims=[(br.convert_triangles(tri), 0), (br.convert_triangles(tri), 1), (br.convert_triangles(tri), 2)], hidden=False)
    # the three kinds of material a battle model holds, each as material_alpha_mode decides it for the game's own floats
    mats = []
    for name, floats in (('Body', dict(_BlendMode=0.0, _SrcBlend=1.0, _DstBlend=0.0, _ConstantAlpha=1.0)),
                         ('Glow', dict(_BlendMode=2.0, _SrcBlend=5.0, _DstBlend=1.0, _ConstantAlpha=0.5)),
                         ('Light', dict(_BlendMode=2.0, _SrcBlend=1.0, _DstBlend=1.0, _ConstantAlpha=1.0))):
        alpha, blend, factor = ey.material_alpha_mode(name, ey.ANALYSED_SHADER, floats, floats['_ConstantAlpha'])
        mats.append(material(name, tiny_png(), (br.GL_REPEAT, br.GL_REPEAT), alpha, blend, factor))
    data, _ = br.write_model(sk, [mesh], mats, {'Walk': ('fi20_walk01', bc.Clip(walk_clip()))})
    j, _ = br.parse_glb(data)
    got = {m['name']: (m.get('alphaMode', 'OPAQUE'), m['extras']['lg'].get('blend'), m['pbrMetallicRoughness'].get('baseColorFactor')) for m in j['materials']}
    assert got == {'Body': ('OPAQUE', None, None), 'Glow': ('BLEND', 'add', [1.0, 1.0, 1.0, 0.5]), 'Light': ('BLEND', 'add_one', None)}
    assert {m['extras']['lg']['shader'] for m in j['materials']} == {SHADER}, "the shader's own name, never a stand-in"


def test_a_picture_is_one_image_per_distinct_png_whatever_material_names_it():
    """Two bakes of one eye material (two submeshes of a renderer use it over different areas) carry one name and two pictures: each keeps its
    own; two materials that hold the same picture share one image."""
    sk = br.Skeleton(prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
    tri = br.convert_triangles([(0, 1, 2)])
    mesh = dict(name='Eye', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1, 0))], nrm=[br.convert_vertex((0, 0, 1))] * 3,
                uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3, weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2],
                ibm=[[[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]], prims=[(tri, 0), (tri, 1), (tri, 2)], hidden=False)
    other = tiny_png(1)
    wrap = (br.GL_CLAMP, br.GL_CLAMP)
    mats = [material('Eye__Face', tiny_png(), wrap), material('Eye__Face', other, wrap), material('Body', tiny_png(), wrap)]
    data, _ = br.write_model(sk, [mesh], mats, {'Walk': ('fi20_walk01', bc.Clip(walk_clip()))})
    j, blob = br.parse_glb(data)
    src = [j['textures'][m['pbrMetallicRoughness']['baseColorTexture']['index']]['source'] for m in j['materials']]
    assert src[0] != src[1] and src[0] == src[2] and len(j['images']) == 2
