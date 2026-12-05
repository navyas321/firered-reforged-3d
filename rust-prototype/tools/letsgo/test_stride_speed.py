"""stride_speed.py on a tiny made-up clip (BL-3183): a one-bone foot whose sole is planted for half the cycle while it
travels backward at 1.0 m/s, then lifted and carried forward. No game file is read.
Run: python -I tools/letsgo/test_stride_speed.py (or python -m pytest tools/letsgo/test_stride_speed.py)."""
import json, math, os, struct, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import stride_speed as S


def pad(b, n=4):
    return b + bytes((-len(b)) % n)


def make_glb(path, keys, with_foot=True):
    """A skinned triangle on the node LFoot (child of Origin); the clip 'Walk' moves LFoot through `keys`, a list of
    (time, y, z)."""
    chunks, views, accessors = bytearray(), [], []

    def add(data, ctype, count, typ, **extra):
        off = len(chunks)
        chunks.extend(pad(data))
        views.append({'buffer': 0, 'byteOffset': off, 'byteLength': len(data)})
        a = {'bufferView': len(views) - 1, 'componentType': ctype, 'count': count, 'type': typ}
        a.update(extra)
        accessors.append(a)
        return len(accessors) - 1

    pos = add(struct.pack('<9f', 0, 0, 0, 0.1, 0, 0, 0, 0, 0.1), 5126, 3, 'VEC3', min=[0, 0, 0], max=[0.1, 0, 0.1])
    jts = add(bytes([0, 0, 0, 0] * 3), 5121, 3, 'VEC4')
    wts = add(struct.pack('<12f', *([1, 0, 0, 0] * 3)), 5126, 3, 'VEC4')
    ibm = add(struct.pack('<16f', *np.eye(4).T.flatten()), 5126, 1, 'MAT4')
    times = add(struct.pack('<%df' % len(keys), *[k[0] for k in keys]), 5126, len(keys), 'SCALAR')
    trans = add(struct.pack('<%df' % (3 * len(keys)), *[v for k in keys for v in (0.0, k[1], k[2])]), 5126, len(keys), 'VEC3')
    name = 'LFoot' if with_foot else 'Knee'
    j = {
        'asset': {'version': '2.0'}, 'scene': 0, 'scenes': [{'nodes': [0]}],
        'nodes': [{'name': 'root', 'children': [1, 3]}, {'name': 'Origin', 'children': [2]}, {'name': name}, {'name': 'mesh', 'mesh': 0, 'skin': 0}],
        'meshes': [{'primitives': [{'attributes': {'POSITION': pos, 'JOINTS_0': jts, 'WEIGHTS_0': wts}}]}],
        'skins': [{'joints': [2], 'inverseBindMatrices': ibm}],
        'animations': [{'name': 'Walk', 'channels': [{'sampler': 0, 'target': {'node': 2, 'path': 'translation'}}],
                        'samplers': [{'input': times, 'output': trans, 'interpolation': 'LINEAR'}]}],
        'accessors': accessors, 'bufferViews': views, 'buffers': [{'byteLength': len(chunks)}],
    }
    js = pad(json.dumps(j).encode(), 4).replace(b'\x00', b' ')
    body = pad(bytes(chunks))
    out = struct.pack('<4sII', b'glTF', 2, 12 + 8 + len(js) + 8 + len(body)) + struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(body), b'BIN\x00') + body
    open(path, 'wb').write(out)


# One second: planted (y 0) while z goes 0.25 -> -0.25 in half a second (1.0 m/s backward), lifted, carried forward, set down.
CYCLE = [(0.0, 0.0, 0.25), (0.5, 0.0, -0.25), (0.55, 0.1, -0.25), (0.95, 0.1, 0.25), (1.0, 0.0, 0.25)]


def test_stride_of_a_planted_foot():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'foot.glb')
        make_glb(p, CYCLE)
        rig = S.Rig(p)
        dur, _, paths = rig.foot_paths('Walk')
        stride, _ = S.analyse(paths, dur)
        assert stride is not None and abs(stride - 1.0) < 0.05, stride
        # The foot stays where it is on the ground when the ground passes at 1.0 m/s and the clip plays at 1x ...
        still = S.slide_cm(paths, dur, 1.0, 1.0)
        # ... and slides when the clip plays twice as fast over that ground (2.0 m/s of foot travel against 1.0).
        fast = S.slide_cm(paths, dur, 1.0, 2.0)
        assert still < 1.0 and fast > 10 * max(still, 0.5), (still, fast)
        # The walk starts where the foot has just been planted: the cycle's start.
        assert S.start_phase(paths, dur) < 0.05 or S.start_phase(paths, dur) > 0.95
        # measure_glb is what the importers write: Walk measured, Idle and Run left 0 (no such clip).
        got = S.measure_glb(p)
        assert abs(got['stride_speed'][1] - 1.0) < 0.05 and got['stride_speed'][0] == 0.0 and got['stride_speed'][2] == 0.0


def eased_cycle():
    """The same cycle with the stance eased in and out (the foot's speed over it is 0, 1.5, 0 m/s, not 1): a planted foot that no
    single playback rate holds still."""
    keys = []
    for i in range(0, 26):
        u = i / 25.0
        keys.append((0.5 * u, 0.0, 0.25 - 0.5 * (u * u * (3 - 2 * u))))
    return keys + [(0.55, 0.1, -0.25), (0.95, 0.1, 0.25), (1.0, 0.0, 0.25)]


def test_a_clip_that_slides_is_written_with_a_warp_that_stops_the_slide_and_one_that_stands_is_left_alone():
    """The importers' path end to end (0.18.0): measure_glb of a made .glb gives `clip_warp` for a Walk clip that slides over the
    bound, the curve it holds is what the slide is measured through, and a clip that stands as it is gets none."""
    with tempfile.TemporaryDirectory() as d:
        eased, steady = os.path.join(d, 'eased.glb'), os.path.join(d, 'steady.glb')
        make_glb(eased, eased_cycle())
        make_glb(steady, CYCLE)
        rig = S.Rig(eased)
        dur, _, paths = rig.foot_paths('Walk')
        stride, _ = S.analyse(paths, dur)
        before = S.slide_cm_warped(paths, dur, stride, 1.0, np.ones(S.SAMPLES))
        assert before > S.SLIDE_BOUND_CM, before
        got = S.measure_glb(eased)
        warp = got['clip_warp'][1]
        assert got['clip_warp'][0] is None and got['clip_warp'][2] is None
        assert warp['knots'][0] == [0.0, 0.0] and warp['knots'][-1] == [1.0, 1.0] and abs(warp['dur'] - 1.0) < 1e-6
        assert all(b[0] >= a[0] and b[1] >= a[1] for a, b in zip(warp['knots'], warp['knots'][1:])), 'the curve only goes forward'
        after = S.slide_cm_warped(paths, dur, stride, 1.0, S.gains_of_knots(warp['knots']))
        assert after < S.SLIDE_BOUND_CM, (before, after)
        # it holds at the game's own rate over its own pace too (a rate and a pace the importer never saw)
        assert S.slide_cm_warped(paths, dur, 1.7 * stride, 1.7, S.gains_of_knots(warp['knots'])) < S.SLIDE_BOUND_CM
        # a clip that stands as it is is not touched (the people and the other 86 stay as they were)
        assert 'clip_warp' not in S.measure_glb(steady)


def test_a_model_with_no_foot_has_no_stride():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'blob.glb')
        make_glb(p, CYCLE, with_foot=False)
        assert S.measure_glb(p) == dict(stride_speed=[0.0, 0.0, 0.0], plant_start_s=[0.0, 0.0, 0.0])


def test_a_foot_that_never_leaves_the_ground_is_no_stride():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'slide.glb')
        make_glb(p, [(0.0, 0.0, 0.1), (1.0, 0.0, 0.1)])
        assert S.measure_glb(p)['stride_speed'][1] == 0.0


def test_gait_for_picks_the_clip_whose_rate_is_inside_the_range():
    # RED's stride speeds at FireRed's 3.73 tiles a second: Walk would be 3.3x, Run 0.78x.
    clip, rate, listed = S.gait_for(1.125, 4.76, 3.73)
    assert clip == 2 and abs(rate - 0.784) < 0.01 and not listed
    clip, rate, listed = S.gait_for(1.0, 8.0, 3.73)   # neither inside: the nearer, its true rate, listed
    assert clip == 2 and listed and abs(rate - 0.466) < 0.01
    assert S.gait_for(0, 0, 3.73) == (1, 1.0, False)


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)
