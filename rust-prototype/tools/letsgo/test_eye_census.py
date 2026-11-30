"""Tests for eye_census.py with a made-up model (no game files)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import eye_census as e

MODEL = dict(
    textures=['p_Eye_col', 'p_Iris_col', 'p_Body_col', 'p_Mark_col', 'dummy_col'],
    materials=[
        # Left and right eye share one picture pair: the iris case (both switches, clear colour, solid layer).
        dict(name='EyeR', maps=[('Col0Tex', 0), ('LyCol0Tex', 1)], switches={'Layer1Enable': True, 'SwitchPriority': True}),
        dict(name='EyeL', maps=[('Col0Tex', 0), ('LyCol0Tex', 1)], switches={'Layer1Enable': True, 'SwitchPriority': True}),
        # A plain eye with a dummy layer: an eye row, no real layer.
        dict(name='CEye', maps=[('Col0Tex', 0), ('LyCol0Tex', 4)], switches={}),
        # A body marking with a real layer: a row although its name has no "eye".
        dict(name='BodyB', maps=[('Col0Tex', 2), ('LyCol0Tex', 3)], switches={'Layer1Enable': True}),
        # A body with no layer: not a row.
        dict(name='Body', maps=[('Col0Tex', 2)], switches={}),
    ])
CLEAR_WHITE = (255, 255, 255, 0)
SOLID = (10, 10, 10, 255)
STATS = {
    'p_Eye_col': e.picture_stats([CLEAR_WHITE] * 3 + [(0, 0, 0, 0)] + [SOLID] * 4),
    'p_Iris_col': e.picture_stats([SOLID] * 4),
    'p_Body_col': e.picture_stats([SOLID] * 4),
    'p_Mark_col': e.picture_stats([CLEAR_WHITE, SOLID]),
}


def test_picture_stats():
    s = STATS['p_Eye_col']
    assert s == dict(clear=4, white=3, alpha_min=0)
    assert e.picture_stats([(255, 255, 255, 127), (255, 255, 255, 128)])['clear'] == 1


def test_rows_and_their_fields():
    rows = e.eye_rows('p', MODEL, STATS)
    assert [r['mat'] for r in rows] == ['EyeR', 'EyeL', 'CEye', 'BodyB']
    r = rows[0]
    assert (r['col'], r['layer'], r['layer1'], r['priority'], r['col_clear'], r['col_white_under_clear'], r['layer_clear']) == \
        ('p_Eye_col', 'p_Iris_col', True, True, 4, 0.75, False)
    assert rows[2]['layer'] is None
    assert rows[3]['layer'] == 'p_Mark_col' and rows[3]['priority'] is False and rows[3]['layer_clear'] is True


def test_grouping_per_picture_pair_and_per_material():
    t = e.totals(e.eye_rows('p', MODEL, STATS))
    assert t['per_material']['rows'] == 4 and t['per_material']['iris_case'] == 2
    pp = t['per_picture_pair']
    assert (pp['rows'], pp['packs'], pp['real_layer'], pp['iris_case']) == (3, 1, 2, 1)
    assert pp['by_pattern'] == {
        'layer, Layer1Enable, SwitchPriority, colour has clear texels, layer solid': 1,
        'no real layer': 1,
        'layer, Layer1Enable, no SwitchPriority, colour solid, layer has clear texels': 1,
    }


if __name__ == '__main__':
    for n, f in list(globals().items()):
        if n.startswith('test_'):
            f()
    print('ok')
