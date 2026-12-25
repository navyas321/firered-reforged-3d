"""stride_speed.py on a tiny made-up clip (BL-3183): a one-bone foot whose sole is planted for half the cycle while it
travels backward at 1.0 m/s, then lifted and carried forward. No game file is read.
Run: python -I tools/letsgo/test_stride_speed.py (or python -m pytest tools/letsgo/test_stride_speed.py)."""
import json, math, os, struct, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import stride_speed as S


def pad(b, n=4):
    return b + bytes((-len(b)) % n)


def make_glb(path, keys, with_foot=True, clip='Walk', other_skin_first=False, bone=None):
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
    add_pos = add(struct.pack('<9f', 0, 1, 0, 0.1, 1, 0, 0, 1, 0.1), 5126, 3, 'VEC3', min=[0, 1, 0], max=[0.1, 1, 0.1])
    name = bone or ('LFoot' if with_foot else 'Knee')
    j = {
        'asset': {'version': '2.0'}, 'scene': 0, 'scenes': [{'nodes': [0]}],
        'nodes': [{'name': 'root', 'children': [1, 3]}, {'name': 'Origin', 'children': [2]}, {'name': name}, {'name': 'mesh', 'mesh': 0, 'skin': 0}],
        'meshes': [{'primitives': [{'attributes': {'POSITION': pos, 'JOINTS_0': jts, 'WEIGHTS_0': wts}}]}],
        'skins': [{'joints': [2], 'inverseBindMatrices': ibm}],
        'animations': [{'name': clip, 'channels': [{'sampler': 0, 'target': {'node': 2, 'path': 'translation'}}],
                        'samplers': [{'input': times, 'output': trans, 'interpolation': 'LINEAR'}]}],
        'accessors': accessors, 'bufferViews': views, 'buffers': [{'byteLength': len(chunks)}],
    }
    if other_skin_first:
        # Brilliant Diamond's shape: a mesh with its own skin (other joints) ahead of the body's, and the body's vertices
        # listed once per material (the same accessors in each primitive).
        j['skins'].insert(0, {'joints': [1], 'inverseBindMatrices': ibm})
        j['nodes'][3]['skin'] = 1
        j['meshes'][0]['primitives'] *= 2
        j['meshes'].append({'primitives': [{'attributes': {'POSITION': add_pos, 'JOINTS_0': jts, 'WEIGHTS_0': wts}}]})
        j['nodes'].insert(3, {'name': 'hair', 'mesh': 1, 'skin': 0})
        j['nodes'][0]['children'] = [1, 3, 4]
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


def test_the_feet_are_read_whatever_skin_the_mesh_of_them_is_on():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'two.glb')
        make_glb(p, CYCLE, other_skin_first=True)
        rig = S.Rig(p)
        assert len(rig.skin_data()[2]) == 9, len(rig.skin_data()[2])   # both meshes
        got = S.measure_glb(p)
        assert abs(got['stride_speed'][1] - 1.0) < 0.05, got


def test_a_step_far_under_the_recorded_figure_is_left_out():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'foot.glb')
        make_glb(p, CYCLE)
        assert S.measure_glb(p, recorded=[0, 2.5, 0], least=0.5)['stride_speed'][1] == 0.0
        assert abs(S.measure_glb(p, recorded=[0, 1.5, 0], least=0.5)['stride_speed'][1] - 1.0) < 0.05
        assert abs(S.measure_glb(p, recorded=[0, 2.5, 0])['stride_speed'][1] - 1.0) < 0.05


def test_a_step_at_the_toe_is_taken_beside_the_games_figure():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'toe.glb')
        make_glb(p, CYCLE, bone='LToe')
        assert abs(S.measure_glb(p, recorded=[0, 1.1, 0], least=0.5)['stride_speed'][1] - 1.0) < 0.05
        assert S.measure_glb(p, recorded=[0, 1.8, 0], least=0.5)['stride_speed'][1] == 0.0
        assert S.measure_glb(p, recorded=[0, 1.1, 0])['stride_speed'][1] == 0.0


def test_a_model_with_no_foot_has_no_stride():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'blob.glb')
        make_glb(p, CYCLE, with_foot=False)
        assert S.measure_glb(p) == dict(stride_speed=[0.0, 0.0, 0.0], plant_start_s=[0.0, 0.0, 0.0], clip_s=[0.0, 1.0, 0.0])   # (the length is said, feet or none)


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


# The stance rule (0.17.1): a foot is planted only in its stance. One second: planted (y 0) while z goes 0.25 -> -0.25 (1.0 m/s backward) for
# half the cycle, lifted high and carried forward, then it SKIMS: level, 8 mm up (inside PLANT_TOL_M of the lowest) and moving forward at
# 1.0 m/s for the last quarter. Height alone calls the skim planted.
SKIM = [(0.0, 0.0, 0.25), (0.5, 0.0, -0.25), (0.55, 0.1, -0.2), (0.74, 0.1, -0.02), (0.75, 0.008, 0.0), (1.0, 0.008, 0.25)]


def test_a_skimming_swing_foot_is_not_planted_and_adds_no_slide():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'skim.glb')
        make_glb(p, SKIM)
        dur, _, paths = S.Rig(p).foot_paths('Walk')
        name = next(iter(paths))
        low = paths[name][:, 1].min()
        by_height = paths[name][:, 1] <= low + S.PLANT_TOL_M
        stance = S.planted_masks(paths, dur)[name]
        n = S.SAMPLES
        assert by_height.sum() > 1.4 * stance.sum(), 'the skim is low, so height alone would have called it planted'
        assert stance.sum() >= 0.4 * n and not stance[int(0.6 * n):].any(), 'only the first half, where the foot goes back, is the stance'
        stride, _ = S.analyse(paths, dur)
        assert abs(stride - 1.0) < 0.05, stride
        # a step of one second over one metre covers the cycle once: what height alone would have measured, against the stance's own
        height_only = 100 * np.abs(1.0 - S._back_speed(paths[name], dur))[by_height].sum() * dur / n
        assert height_only > 20.0, height_only
        assert S.slide_cm(paths, dur, stride, 1.0) < 3.0   # the stance is a foot held still by the ground; the skim adds nothing
        assert S.slide_cm_warped(paths, dur, stride, 1.0, np.ones(S.SAMPLES)) < 3.0
        # the warp and the foot plan read the same stance
        assert S.foot_stances(paths, dur)[name.split('#')[0]].tolist() == stance.tolist()


def test_a_planted_foot_keeps_its_whole_stance_including_the_eased_ends():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'eased.glb')
        make_glb(p, eased_cycle())
        dur, _, paths = S.Rig(p).foot_paths('Walk')
        stance = next(iter(S.planted_masks(paths, dur).values()))
        n = S.SAMPLES
        assert stance[2:int(0.5 * n) - 2].all(), 'the foot standing on the ground while the ease starts and ends is still planted'
        assert not stance[int(0.55 * n):int(0.95 * n)].any()


def test_a_foot_carried_forward_along_the_ground_is_never_planted():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'glide.glb')
        make_glb(p, [(0.0, 0.0, -0.25), (0.9, 0.0, 0.25), (0.95, 0.1, 0.25), (1.0, 0.0, -0.25)])
        dur, _, paths = S.Rig(p).foot_paths('Walk')
        assert S.planted_masks(paths, dur) == {}
        assert S.measure_glb(p)['stride_speed'][1] == 0.0


def test_a_loop_of_two_steps_keeps_both_stances():
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, 'two.glb')
        make_glb(p, [(0.0, 0.0, 0.25), (0.25, 0.0, -0.25), (0.3, 0.1, -0.25), (0.45, 0.1, 0.25), (0.5, 0.0, 0.25),
                     (0.75, 0.0, -0.25), (0.8, 0.1, -0.25), (0.95, 0.1, 0.25), (1.0, 0.0, 0.25)])
        dur, _, paths = S.Rig(p).foot_paths('Walk')
        stance = next(iter(S.foot_stances(paths, dur).values()))
        assert len(S.stance_runs(stance)) == 2 and stance.sum() >= 0.4 * S.SAMPLES


def test_the_measure_is_written_again_into_a_made_manifest_for_the_kinds_named():
    import json
    with tempfile.TemporaryDirectory() as d:
        make_glb(os.path.join(d, 'run.glb'), CYCLE, clip='Run')
        mf = os.path.join(d, 'slice-models.json')
        rows = [dict(key=k, dex=1, file='models/run.glb', clip_speed=[0, 0, 1], hop_over=7.0, height=1) for k in ('a', 'b')]
        json.dump(rows, open(mf, 'w'))
        assert S.write_again(mf, {'a'}) == 1
        a, b = json.load(open(mf))
        assert a['stride_speed'][2] > 0 and 'hop_over' not in a and a['height'] == 1
        assert b['hop_over'] == 7.0 and 'stride_speed' not in b


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)


# ---- clip_rate (foot-slide-rate): a Run clip the game would play at the edge 3.0 though its true rate is higher ----

def fake_slide(table):
    """A stand-in for slide_cm: the slide (cm) at each rate in `table`, keyed by rate rounded to 2 places."""
    return lambda paths, dur, ground, rate: table.get(round(rate, 2))


def test_the_true_rate_is_kept_only_when_it_stands_the_foot_and_the_edge_does_not():
    pace = S.RUN_CELLS_S
    true = pace / 1.515            # ariados' Run: stride 1.515 against FireRed's run, 4.93x
    ok = fake_slide({3.0: 18.57, round(true, 2): 1.66})
    edge = S.choose_rate_edge(None, 1.0, pace, 1.515, slide=ok)
    assert edge is not None and true <= edge < true + 0.001, edge          # rounded up: the game's rate at this pace is not clamped
    # skitty's Run: already under the bound at the edge (5.43), worse at the true rate (6.68): left as it is
    assert S.choose_rate_edge(None, 1.0, pace, pace / 6.745, slide=fake_slide({3.0: 5.43, 6.74: 6.68, 6.75: 6.68})) is None
    # over the bound at the edge and worse at the true rate: left as it is
    assert S.choose_rate_edge(None, 1.0, pace, 1.515, slide=fake_slide({3.0: 12.0, round(true, 2): 20.0})) is None
    # over the bound at the edge, better at the true rate but still over the bound: left as it is
    assert S.choose_rate_edge(None, 1.0, pace, 1.515, slide=fake_slide({3.0: 12.0, round(true, 2): 8.0})) is None
    # the true rate is inside the range the game plays without a word, or beyond what the tool can measure (over 10x): nothing
    assert S.choose_rate_edge(None, 1.0, pace, pace / 2.0, slide=fake_slide({3.0: 12.0, 2.0: 1.0})) is None
    assert S.choose_rate_edge(None, 1.0, pace, pace / 12.0, slide=fake_slide({3.0: 12.0, 12.0: 1.0})) is None
    # a clip without a stride has no true rate
    assert S.choose_rate_edge(None, 1.0, pace, None, slide=ok) is None


def test_a_run_clip_of_a_slow_stride_is_written_with_the_rate_that_stands_its_foot_and_a_walk_clip_or_a_steady_run_is_not():
    with tempfile.TemporaryDirectory() as d:
        run = os.path.join(d, 'run.glb')
        walk = os.path.join(d, 'walk.glb')
        make_glb(run, CYCLE, clip='Run')          # stride 1.0 against a run of 7.47: 7.47x, played at 3.0 today
        make_glb(walk, CYCLE, clip='Walk')
        got = S.measure_glb(run)
        assert abs(got['stride_speed'][2] - 1.0) < 0.05
        rates = got.get('clip_rate')
        assert rates is not None and rates[0] == 0 and rates[1] == 0 and abs(rates[2] - S.RUN_CELLS_S / got['stride_speed'][2]) < 0.01, got
        rig = S.Rig(run)
        dur, _, paths = rig.foot_paths('Run')
        assert S.slide_cm(paths, dur, S.RUN_CELLS_S, S.RUN_CELLS_S / got['stride_speed'][2]) <= S.SLIDE_BOUND_CM
        assert S.slide_cm(paths, dur, S.RUN_CELLS_S, S.RATE_EDGE) > S.SLIDE_BOUND_CM, 'at the edge the foot slid'
        assert 'clip_rate' not in S.measure_glb(walk), 'a Walk clip is not touched'


def test_the_game_plays_a_clip_at_its_written_rate_and_the_tools_gait_mirrors_it():
    pace = S.RUN_CELLS_S
    clip, rate, listed = S.gait_for(0.0, 1.515, pace)
    assert clip == 2 and rate == S.RATE_EDGE and listed, 'today: the edge'
    clip, rate, listed = S.gait_for(0.0, 1.515, pace, edges=[0, 0, 4.95])
    assert clip == 2 and abs(rate - pace / 1.515) < 1e-6 and listed, rate     # the true rate, below the written edge
    clip, rate, listed = S.gait_for(0.0, 0.5, pace, edges=[0, 0, 4.95])
    assert clip == 2 and rate == 4.95, 'a faster true rate is held at the written edge'
    assert S.gait_for(0.0, 1.515, pace, edges=[0, 0, 0])[1] == S.RATE_EDGE, 'no written edge: the edge'
    assert S.gait_for(0.0, 1.515, pace, edges=[0, 0, 2.0])[1] == S.RATE_EDGE, 'an edge below the usual one is not read'


# ---- the flier rule (foot-slide-rate): a foot that never comes near the ground has no stance ----

def lifted(keys, height):
    return [(t, y + height, z) for t, y, z in keys]


def test_a_foot_whose_lowest_point_stays_high_has_no_stance_and_a_low_one_keeps_its_stride():
    with tempfile.TemporaryDirectory() as d:
        flier, floater, walker = (os.path.join(d, n) for n in ('flier.glb', 'floater.glb', 'walker.glb'))
        make_glb(flier, lifted(CYCLE, 1.6))          # pidgeot_mega's feet: 1.6 m up the whole cycle
        make_glb(floater, lifted(CYCLE, 0.2))        # a kind that floats low keeps today's behaviour
        make_glb(walker, CYCLE)
        assert S.measure_glb(flier)['stride_speed'][1] == 0.0, 'no foot on the ground, no stride (the game keeps the recorded speed)'
        assert 'clip_warp' not in S.measure_glb(flier)
        assert abs(S.measure_glb(floater)['stride_speed'][1] - 1.0) < 0.05
        assert abs(S.measure_glb(walker)['stride_speed'][1] - 1.0) < 0.05


def test_a_hind_foot_on_the_ground_keeps_a_fore_paw_step_from_being_a_flight(monkeypatch):
    # A four-legged kind whose Foot bones take no step: the fore paw walks (down half the cycle, lifted the other half), the hind
    # foot stays on the ground all through.
    t = np.arange(S.SAMPLES) / S.SAMPLES
    z = np.where(t < 0.5, 0.25 - t, -0.25 + (t - 0.5))
    paw = np.stack([0 * t, np.where(t < 0.5, 0.0, 0.1), z], axis=1)
    hind = np.zeros((S.SAMPLES, 3))

    class Fake:
        clips = {'Walk': (1.0, {})}
        feet = lambda self: ['Foot']
        named = lambda self, word: []
        hands = lambda self: ['Hand']
        foot_paths = lambda self, clip, bones=None: (1.0, t, {'Hand#0': paw} if bones == ['Hand'] else {'Foot#0': hind})

    monkeypatch.setattr(S, 'Rig', lambda path: Fake())
    out = S.measure_glb('quadruped', recorded=[0, 1.0, 0], least=0.5)
    assert abs(out['stride_speed'][1] - 1.0) < 0.1 and out['clip_air'][1] == []
