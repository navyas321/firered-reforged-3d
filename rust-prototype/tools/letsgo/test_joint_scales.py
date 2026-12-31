"""BL-3241: a joint's scale is not handed down to its children (Let's Go's joints compensate for it), so the .glb, whose
format hands every scale down, must draw the same body. The pure checks below need no files; the real-path check
(PIKACHU's own pack, whose Idle scales Spine1 and Spine2 on x) needs your own Let's Go files (FIRERED_LETSGO_ROMFS) and
is skipped without them. Run: python -m pytest tools/letsgo/test_joint_scales.py (or run the file)."""
import json, math, os, struct, sys, tempfile
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import char2glb

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')
Q0 = (0.0, 0.0, 0.0, 1.0)
QZ90 = (0.0, 0.0, math.sin(math.pi / 4), math.cos(math.pi / 4))


def test_a_childs_size_is_its_own_and_its_offset_follows_the_parents_scale():
    bones = [dict(name='a', parent=-1), dict(name='b', parent=0), dict(name='c', parent=1)]
    locs = [((0, 0, 0), Q0, (1, 1, 1)), ((0, 2, 0), Q0, (0.5, 1, 1)), ((1, 0, 0), QZ90, (1, 1, 1))]
    w = char2glb.world_matrices(bones, locs)
    assert np.allclose(w[1][:3, 3], (0, 2, 0))
    assert np.allclose(np.diag(w[1][:3, :3]), (0.5, 1, 1))
    # c sits at b + (0.5 * 1, 0, 0): its offset is scaled by b's x scale; its size is its own (a pure quarter turn).
    assert np.allclose(w[2][:3, 3], (0.5, 2, 0))
    assert np.allclose(w[2][:3, :3], np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1]]), atol=1e-6)


def test_a_scaled_and_turned_middle_joint_by_hand():
    # a at the origin; b 2 up, turned a quarter about z and scaled 0.5 on its own x; c 1 along b's x; d 1 along c's y.
    bones = [dict(name='a', parent=-1), dict(name='b', parent=0), dict(name='c', parent=1), dict(name='d', parent=2)]
    locs = [((0, 0, 0), Q0, (1, 1, 1)), ((0, 2, 0), QZ90, (0.5, 1, 1)), ((1, 0, 0), Q0, (1, 1, 1)), ((0, 1, 0), Q0, (1, 1, 1))]
    w = char2glb.world_matrices(bones, locs)
    # c: b's own x axis runs up (the quarter turn) and b's x scale is 0.5, so c is 0.5 above b: (0, 2.5, 0). Its own size is
    # untouched and it only turns with b: x up, y to the left.
    assert np.allclose(w[2][:3, 3], (0, 2.5, 0), atol=1e-6)
    assert np.allclose(w[2][:3, :3], np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1]]), atol=1e-6)
    # d: 1 along c's y, which points left (-x): (-1, 2.5, 0), not (-0.5, ...) or any size of b's.
    assert np.allclose(w[3][:3, 3], (-1, 2.5, 0), atol=1e-6)


def test_a_scale_goes_to_a_child_that_does_not_hold_it_back():
    # SEISMIC TOSS's beam: the joint grows 0.1 to 5 and the core under it (100 units up) must reach 500 and be as long again.
    bones = [dict(name='a', parent=-1), dict(name='beam', parent=0), dict(name='core', parent=1, own_scale=False),
             dict(name='joint', parent=1, own_scale=True), dict(name='tip', parent=2, own_scale=True)]
    locs = [((0, 0, 0), Q0, (1, 1, 1)), ((0, 0, 0), Q0, (1, 5, 1)), ((0, 100, 0), Q0, (1, 1, 1)), ((0, 100, 0), Q0, (1, 1, 1)),
            ((0, 2, 0), Q0, (1, 1, 1))]
    w = char2glb.world_matrices(bones, locs)
    assert np.allclose(w[2][:3, 3], (0, 500, 0)) and np.allclose(np.diag(w[2][:3, :3]), (1, 5, 1))
    assert np.allclose(w[3][:3, 3], (0, 500, 0)) and np.allclose(np.diag(w[3][:3, :3]), (1, 1, 1))
    assert np.allclose(w[4][:3, 3], (0, 510, 0)) and np.allclose(np.diag(w[4][:3, :3]), (1, 5, 1))


def test_the_file_hands_the_scale_down_for_a_move_model_alone(tmp_path, monkeypatch):
    import test_shiny_one_conversion as made
    model = made.model('body')
    at = lambda name, parent, y, own: dict(name=name, parent=parent, rot=(0, 0, 0), trans=(0, y, 0), scale=(1, 1, 1), rigid=False, own_scale=own)
    model['bones'] = [at('root', -1, 0, False), at('beam', 0, 0, False), at('core', 1, 100, False), at('joint', 1, 100, True), at('tip', 2, 2, True)]
    monkeypatch.setattr(char2glb.gfbmdl, 'load', lambda d: model)
    tex = tmp_path / 'tex'
    tex.mkdir()
    made.Image.new('RGBA', (4, 4), (255, 0, 0, 255)).save(tex / 'body.png')
    idle = dict(frames=2, fps=30, bones={'beam': dict(trans=[], rot=[], scale=[(0, (1.0, 0.1, 1.0)), (1, (1.0, 5.0, 1.0))])})
    for hand_down, core_long, tip_up in ((True, 5.0, 510.0), (False, 1.0, 502.0)):
        out = str(tmp_path / ('%d.glb' % hand_down))
        char2glb.convert('zz.gfpak', out, clips={'Idle': idle}, size_rule=lambda h: 1.0, files=[(0, b'\x20\x00\x00\x00P')],
                         texdir=str(tex), hand_down=hand_down)
        worlds, _ = glb_joint_worlds(out, 'Idle', 1 / 30)
        k = worlds[0][0, 0]
        root, beam, core, joint, tip = [(m[1, 3] / k, m[1, 1] / k) for m in worlds]
        assert np.allclose(core, (500.0, core_long)) and np.allclose(joint, (500.0, 1.0)), (hand_down, core, joint)
        assert np.allclose(tip[0], tip_up), (hand_down, tip)


def test_the_helper_is_never_a_joint_and_todays_eight_clips_stay_first():
    import stride_speed, import_letsgo_pokemon as ip
    rig = stride_speed.Rig.__new__(stride_speed.Rig)
    rig.nodes = [dict(name='Hip', children=[1]), dict(name='LFoot', children=[2]), dict(name='LFoot' + char2glb.HELPER_SUFFIX),
                 dict(name='RFoot')]
    rig.names = [n['name'] for n in rig.nodes]
    rig.parent = {1: 0, 2: 1, 3: 0}
    assert rig.names[rig.feet()[0]] == 'LFoot' and [rig.names[i] for i in rig.feet()] == ['LFoot', 'RFoot']
    named = {n: n for n in ('ba10_waitA01', 'fi20_walk01', 'fi21_run01', 'ba20_buturi01', 'ba20_buturi02', 'ba21_tokusyu01',
                            'ba30_damageS01', 'ba41_down01', 'fi01_wait01', 'kw01_wait01')}
    keys = list(ip.clips_from_named(named))
    assert keys[:8] == ['Idle', 'Walk', 'Run', 'Attack', 'Special', 'Hurt', 'Faint', 'FieldIdle'], keys
    assert keys[8:] == ['ba20_buturi01', 'ba20_buturi02', 'ba21_tokusyu01'], keys


def test_snorlax_sleeps_by_the_roads_own_clip():
    """Its pack has no kw21_sleepA: the lying sleep on the road is the event's loop, not its end and not the open-eyed drowse."""
    import import_letsgo_pokemon as ip
    named = {n: n for n in ('ba10_waitA01', 'ev9999_sleep01_end', 'ev9999_sleep01_loop', 'kw20_drowseA01')}
    assert ip.clips_from_named(named)['Sleep'] == 'ev9999_sleep01_loop'
    assert ip.clips_from_named(dict(named, kw21_sleepA01='kw21_sleepA01'))['Sleep'] == 'kw21_sleepA01'
    assert 'Sleep' not in ip.clips_from_named({'ba10_waitA01': 'w', 'kw20_drowseA01': 'd'})


def test_with_no_scale_it_is_the_plain_product():
    rng = np.random.default_rng(3)
    bones = [dict(name='n%d' % i, parent=i - 1) for i in range(5)]
    locs = []
    for i in range(5):
        q = rng.normal(size=4)
        q /= np.linalg.norm(q)
        locs.append((tuple(rng.normal(size=3)), tuple(q), (1, 1, 1)))
    w = char2glb.world_matrices(bones, locs)
    plain = np.eye(4)
    for i in range(5):
        plain = plain @ char2glb.trs_matrix(*locs[i])
        assert np.allclose(w[i], plain)


def glb_joint_worlds(path, clip, frame):
    """Every bone node's world matrix in the file at `frame` of the named clip, the way glTF evaluates it."""
    d = open(path, 'rb').read()
    n = struct.unpack_from('<I', d, 12)[0]
    j = json.loads(d[20:20 + n])
    blob = d[28 + n:]
    def acc(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        k = {'SCALAR': 1, 'VEC3': 3, 'VEC4': 4}[a['type']]
        return np.frombuffer(blob, dtype='<f4', count=a['count'] * k, offset=v.get('byteOffset', 0) + a.get('byteOffset', 0)).reshape(a['count'], k)
    anim = next(a for a in j['animations'] if a['name'] == clip)
    value = {}
    for ch in anim['channels']:
        s = anim['samplers'][ch['sampler']]
        t, v = acc(s['input']), acc(s['output'])
        t = t[:, 0]
        i = int(np.searchsorted(t, frame, side='right')) - 1
        if i < 0:
            x = v[0]
        elif i >= len(t) - 1:
            x = v[-1]
        else:
            u = (frame - t[i]) / (t[i + 1] - t[i])
            x = v[i] * (1 - u) + v[i + 1] * u
            if ch['target']['path'] == 'rotation':
                x = v[i] + (v[i + 1] * (1 if np.dot(v[i], v[i + 1]) >= 0 else -1) - v[i]) * u
                x = x / np.linalg.norm(x)
        value[(ch['target']['node'], ch['target']['path'])] = x
    nodes = j['nodes']
    parent = {}
    for i, nd in enumerate(nodes):
        for c in nd.get('children', []):
            parent[c] = i
    cache = {}
    def world(i):
        if i not in cache:
            nd = nodes[i]
            t = value.get((i, 'translation'), nd.get('translation', (0, 0, 0)))
            q = value.get((i, 'rotation'), nd.get('rotation', Q0))
            s = value.get((i, 'scale'), nd.get('scale', (1, 1, 1)))
            m = char2glb.trs_matrix(tuple(t), tuple(q), tuple(s))
            cache[i] = (world(parent[i]) @ m) if i in parent else m
        return cache[i]
    joints = j['skins'][0]['joints']
    return [world(k) for k in joints], [nodes[k] for k in range(len(joints))]


def test_pikachus_file_draws_the_body_the_importer_measures():
    if not ROMFS or not os.path.isdir(ROMFS):
        try:
            import pytest
            pytest.skip('FIRERED_LETSGO_ROMFS is not set: needs your own Let\'s Go files')
        except ImportError:
            print('skipped: FIRERED_LETSGO_ROMFS is not set')
            return
    import gfpak, anim_names, import_letsgo_pokemon as ip
    pack = os.path.join(ROMFS, 'bin', 'archive', 'pokemon', 'pm0025_00.gfpak')
    with tempfile.TemporaryDirectory() as work:
        out = os.path.join(work, 'pikachu.glb')
        files = gfpak.read(pack)
        clips = ip.clips_for(pack)
        char2glb.convert(pack, out, texdir=os.path.join(work, 'tex'), clips=clips, size_rule=ip.drawn_height)
        m = char2glb.gfbmdl.load(next(d for _, d in files if d[:4] == b'\x20\x00\x00\x00'))
        bones = m['bones']
        bind = [(tuple(b['trans']), tuple(char2glb.quat_xyz(*b['rot'])), tuple(b['scale'])) for b in bones]
        idle = clips['Idle']
        fps = float(idle['fps'])
        for frame in (0, 7, 19):
            mine = char2glb.world_matrices(bones, char2glb.pose_locals(bones, bind, idle, frame))
            theirs, _ = glb_joint_worlds(out, 'Idle', frame / fps)
            # The file's joints are drawn at the model's own scale, a root node's (the root joint is the identity).
            k = theirs[0][0, 0] / mine[0][0, 0]
            for i, b in enumerate(bones):
                assert np.allclose(theirs[i][:3, :3] / k, mine[i][:3, :3], atol=2e-3), (b['name'], frame)
                assert np.allclose(theirs[i][:3, 3] / k, mine[i][:3, 3], atol=0.05), (b['name'], frame)


if __name__ == '__main__':
    test_a_childs_size_is_its_own_and_its_offset_follows_the_parents_scale()
    test_a_scaled_and_turned_middle_joint_by_hand()
    test_the_helper_is_never_a_joint_and_todays_eight_clips_stay_first()
    test_with_no_scale_it_is_the_plain_product()
    test_pikachus_file_draws_the_body_the_importer_measures()
    print('ok')
