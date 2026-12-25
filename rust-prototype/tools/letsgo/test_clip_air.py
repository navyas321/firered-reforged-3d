"""follower-gait (BUG-5e1a7b55): the stretches of a clip with every limb off the ground, and no hop_over where the game bounds.
Made-up numbers only. Run: python -I -m pytest -q tools/letsgo/test_clip_air.py"""
import os, sys, tempfile
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stride_speed as S
import test_stride_speed as ts

N = 120
RUN = S.RUN_CELLS_S


def limb(name, up, height=0.1, low=0.0):
    """One sole point of `name`: `low` on the ground, `low + height` through the frames `up`."""
    p = np.zeros((N, 3))
    p[:, 1] = low
    p[list(up), 1] = low + height
    return {name + '#0': p}


def test_two_feet_off_the_ground_together_are_one_stretch():
    feet = {**limb('LFoot', range(30, 90)), **limb('RFoot', range(30, 90))}
    assert S.air_stretches(feet, {}) == [[0.25, 0.75]]


def test_a_fore_limb_that_is_down_counts_and_a_swinging_arm_does_not():
    feet = {**limb('LFoot', range(30, 90)), **limb('RFoot', range(30, 90))}
    assert S.air_stretches(feet, limb('LHand', range(0, 0))) == [], 'a fore paw on the ground the whole time'
    assert S.air_stretches(feet, limb('LHand', range(0, 0), low=0.2)) == [[0.25, 0.75]], 'an arm 20 cm up'


def test_a_stretch_over_the_end_of_the_clip_goes_past_one_and_a_stray_frame_is_none():
    up = list(range(108, N)) + list(range(0, 18))
    assert S.air_stretches(limb('LFoot', up), {}) == [[0.9, 1.15]]
    assert S.air_stretches(limb('LFoot', range(40, 43)), {}) == []


def test_the_game_s_bound_is_told_from_its_numbers():
    assert S.bounds_at(RUN, 0.3667, 1.2608, 0.4583) and S.bounds_at(S.WALK_CELLS_S, 0.3667, 1.2608, 0.4583)
    assert not S.bounds_at(RUN, 1.3333, 0.6001, 0.0), 'a foot always down'
    assert not S.bounds_at(RUN, 0.3, 1.0, 0.2), 'the air part would crawl'
    assert not S.bounds_at(RUN, 1.0, 0.4343, 0.63), 'the ground part would race'
    assert not S.bounds_at(S.WALK_CELLS_S, 0.4, 2.7763, 0.39), 'under the cap already'


def test_a_kind_that_bounds_is_given_no_hop_over_and_one_that_cannot_keeps_it():
    slide = lambda paths, dur, ground, rate: 20.0
    clips = {'Run': (0.3667, None, 1.2608)}
    assert S.choose_hop_over(clips, slide=slide, airs={'Run': 0.4583}) is None
    assert S.choose_hop_over({'Run': (1.3333, None, 0.6001)}, slide=slide, airs={'Run': 0.0}) is not None
    assert S.choose_hop_over(clips, slide=slide) == RUN, 'no air told: held at the cap, it hops at a run as before'


def test_the_measure_is_written_again_into_a_made_manifest_for_the_kinds_named():
    import json
    with tempfile.TemporaryDirectory() as d:
        ts.make_glb(os.path.join(d, 'run.glb'), ts.CYCLE, clip='Run')
        mf = os.path.join(d, 'slice-models.json')
        rows = [dict(key=k, dex=1, file='models/run.glb', clip_speed=[0, 0, 1], hop_over=7.0, height=1) for k in ('a', 'b')]
        json.dump(rows, open(mf, 'w'))
        assert S.write_again(mf, {'a'}) == 1
        a, b = json.load(open(mf))
        assert a['clip_s'] == [0.0, 0.0, 1.0] and a['clip_air'][2] and 'hop_over' not in a and a['height'] == 1
        assert b['hop_over'] == 7.0 and 'clip_air' not in b


def test_a_made_clip_is_given_its_length_and_its_air():
    with tempfile.TemporaryDirectory() as d:
        run = os.path.join(d, 'run.glb')
        ts.make_glb(run, ts.CYCLE, clip='Run')     # planted the first half, in the air from about 0.52 to 0.96
        out = S.measure_glb(run)
        assert out['clip_s'] == [0.0, 0.0, 1.0]
        (start, end), = out['clip_air'][2]
        assert out['clip_air'][1] is None and 0.49 < start < 0.56 and 0.95 < end <= 1.0, out['clip_air']
