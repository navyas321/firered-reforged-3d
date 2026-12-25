"""foot-hop (design FOOT-SLIDE-EIGHT option b): stride_speed.choose_hop_over, on made-up numbers (a stand-in for slide_cm) and on made clips.
No game file. Run: python -I -m pytest -q tools/letsgo/test_hop_over.py"""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stride_speed as S
import test_stride_speed as ts

WALK, RUN = S.WALK_CELLS_S, S.RUN_CELLS_S


def clips_of(walk, run):
    """{'Walk': (dur, paths, stride), 'Run': ...} with no paths: only the numbers a stand-in slide reads."""
    return {name: (1.0, None, s) for name, s in (('Walk', walk), ('Run', run)) if s}


def slide_by(table):
    """A stand-in for slide_cm: the slide (cm) by (pace, rate), both rounded to 2 places, 0 where the table has none."""
    return lambda paths, dur, ground, rate: table.get((round(ground, 2), round(rate, 2)), 0.0)


def test_a_kind_whose_feet_cannot_keep_a_walk_hops_from_the_walk_up():
    # nincada: Walk stride 0.303, Run 0.603; at a walk (3.733) the nearer clip is Run at 6.19x, held at 3.0; at a run 12.4x held at 3.0
    table = {(round(WALK, 2), 3.0): 27.8, (round(RUN, 2), 3.0): 40.7}
    assert S.choose_hop_over(clips_of(0.303, 0.603), slide=slide_by(table)) == WALK


def test_a_kind_that_keeps_a_walk_and_not_a_run_hops_from_the_run_up():
    # trapinch: at a walk 5.8 cm (under the bound), at a run 8.73 cm
    table = {(round(WALK, 2), 3.0): 5.8, (round(RUN, 2), 3.0): 8.73}
    assert S.choose_hop_over(clips_of(0.101, 0.626), slide=slide_by(table)) == RUN


def test_a_passing_clip_a_clip_with_its_rate_and_a_clip_inside_the_range_have_none():
    # skitty: held at 3.0 but only 5.43 cm: under the bound
    assert S.choose_hop_over(clips_of(0.286, 1.107), slide=slide_by({(round(RUN, 2), 3.0): 5.43, (round(WALK, 2), 3.0): 2.0})) is None
    # ariados with its written rate: not held below its true rate, so there is nothing to hop for
    assert S.choose_hop_over(clips_of(0.76, 1.515), edges=[0, 0, 4.95], slide=slide_by({(round(RUN, 2), 4.93): 1.66, (round(WALK, 2), 2.46): 1.0})) is None
    # a kind whose clips run inside 0.6..2.5 at both paces (a person): none, whatever the stand-in says
    assert S.choose_hop_over(clips_of(1.125, 4.76), slide=lambda *a: 99.0) is None
    # no stride at all (a flier, a crawler with no foot): none
    assert S.choose_hop_over({}, slide=lambda *a: 99.0) is None


def test_a_made_steady_clip_is_given_no_hop_over_by_the_importer():
    with tempfile.TemporaryDirectory() as d:
        walk, run = os.path.join(d, 'walk.glb'), os.path.join(d, 'run.glb')
        ts.make_glb(walk, [(t_, y, z * S.WALK_CELLS_S) for t_, y, z in ts.CYCLE], clip='Walk')   # stride 3.73: a FireRed walk plays it at rate 1
        ts.make_glb(run, ts.CYCLE, clip='Run')     # held at 3.0 today but given its true rate (clip_rate): nothing to hop for
        assert 'hop_over' not in S.measure_glb(walk) and 'hop_over' not in S.measure_glb(run)


def test_the_foot_slide_tool_does_not_measure_a_pace_the_game_hops_at():
    import foot_slide as F
    assert F.hops_at({'hop_over': WALK}, WALK) and F.hops_at({'hop_over': WALK}, RUN)
    assert not F.hops_at({'hop_over': RUN}, WALK) and F.hops_at({'hop_over': RUN}, RUN)
    assert not F.hops_at({}, RUN) and not F.hops_at({'hop_over': 0}, RUN) and not F.hops_at({'hop_over': WALK}, None)


# ---- the hop rule uses the strides the game uses: the recorded clip speed where a clip has no measured stride (FOOT-HOP-BOUND option C) ----

def test_a_kind_whose_game_clip_is_a_recorded_run_has_no_hop_over_whatever_its_walk_does():
    # gardevoir: Walk stride 0.497 would slide 32 cm held at 3.0, but it has no Run foot to measure; the game plays Run from its recorded 4.2
    # (0.89 at a walk, 1.78 at a run), a clip nobody has measured and the rule does not touch
    table = {(round(WALK, 2), 3.0): 32.0, (round(RUN, 2), 3.0): 42.6}
    assert S.choose_hop_over(clips_of(0.497, 0), slide=slide_by(table), recorded=[0, 0.497, 4.2]) is None
    # the same model without the recorded speeds (an older import): the Walk clip at its cap is all there is to see, as before
    assert S.choose_hop_over(clips_of(0.497, 0), slide=slide_by(table)) == WALK


def test_a_recorded_speed_does_not_change_a_kind_whose_both_clips_are_measured():
    table = {(round(WALK, 2), 3.0): 27.8, (round(RUN, 2), 3.0): 40.7}
    assert S.choose_hop_over(clips_of(0.303, 0.603), slide=slide_by(table), recorded=[0, 0.303, 0.603]) == WALK     # nincada
    table = {(round(WALK, 2), 3.0): 5.8, (round(RUN, 2), 3.0): 8.73}
    assert S.choose_hop_over(clips_of(0.101, 0.626), slide=slide_by(table), recorded=[0, 0.1, 0.6]) == RUN           # trapinch


def test_a_recorded_speed_stands_in_for_a_missing_stride_in_the_choice_of_the_clip_only():
    # a Walk with a measured stride 0.5 and a Run with none, recorded 40 m/s: the Run clip is far outside the range at both paces (rate 0.09,
    # 0.19), so the game plays the Walk at its cap and the Walk's slide counts
    table = {(round(WALK, 2), 3.0): 10.0, (round(RUN, 2), 3.0): 12.0}
    assert S.choose_hop_over(clips_of(0.5, 0), slide=slide_by(table), recorded=[0, 0.5, 40.0]) == WALK


def test_the_importers_measure_passes_the_recorded_speeds_so_a_run_the_game_plays_is_not_hopped_for():
    was, S.CYCLES_MAX = S.CYCLES_MAX, 4.5     # these made clips' numbers are a cap of 4.5's
    try:
        with tempfile.TemporaryDirectory() as d:
            walk = os.path.join(d, 'walk.glb')
            ts.make_glb(walk, ts.CYCLE, clip='Walk')    # stride 1.0, held at 3.0 at a follower's pace: slides over 6 cm
            assert S.measure_glb(walk)['hop_over'] == round(WALK, 3)                                    # nothing recorded: as before
            assert 'hop_over' not in S.measure_glb(walk, recorded=[0, 1.0, 4.2])               # the game plays Run (0.89 / 1.78)
            assert 'hop_over' not in S.import_fields(walk, 'k', recorded=[0, 1.0, 4.2])
            assert S.import_fields(walk, 'k')['hop_over'] == round(WALK, 3)
    finally:
        S.CYCLES_MAX = was


def test_every_importer_that_measures_a_model_hands_over_the_recorded_clip_speeds():
    here = os.path.dirname(os.path.abspath(__file__))
    for name, call in (('bdsp_import.py', 'st.measured_fields('), ('import_letsgo_pokemon.py', 'stride_speed.import_fields('),
                       ('import_letsgo_trainers.py', 'stride_speed.import_fields(')):
        with open(os.path.join(here, name), encoding='utf-8') as f:
            src = f.read()
        i = src.index(call)
        assert 'recorded=' in src[i:src.index('\n', i)], '%s measures a model without the recorded clip speeds: the hop rule would judge clips the game does not play' % name
