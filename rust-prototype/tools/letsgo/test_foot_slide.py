"""foot_slide.py's pure helpers (the grid, the best rate, the verdict, the summary) on made-up numbers; no model is read.
Run: python -I tools/letsgo/test_foot_slide.py (or python -m pytest tools/letsgo/test_foot_slide.py)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import foot_slide as F


def test_the_grid_runs_from_the_lowest_rate_to_the_highest():
    g = F.rate_grid(0.05)
    assert g[0] == 0.6 and g[-1] == 2.5 and len(g) == 39


def test_the_best_rate_is_the_one_with_the_least_slide_and_ties_go_nearer_one():
    rates = F.rate_grid(0.1)
    assert F.best_rate(lambda r: abs(r - 1.3), rates) == (1.3, 0.0)
    assert F.best_rate(lambda r: 5.0, rates)[0] == 1.0
    assert F.best_rate(lambda r: None, rates) == (None, None)


def test_the_verdict_and_the_summary():
    rows = [
        dict(key='a', clip='Walk', game_clip='Walk', slide_game=2.0, stride=1.0),
        dict(key='b', clip='Walk', game_clip='Walk', slide_game=9.0, stride=1.0),
        dict(key='b', clip='Run', game_clip='Walk', slide_game=None, stride=2.0),
        dict(key='c', clip='Walk', game_clip=None, slide_game=None, stride=None),
    ]
    for r in rows:
        r['verdict'] = F.verdict(r, 6.0)
    assert [r['verdict'] for r in rows] == ['ok', 'over', 'unused', 'unmeasured']
    s = F.summarise(rows, 6.0)
    assert (s['rows'], s['played'], s['over'], s['unused'], s['unmeasured'], s['worst_cm']) == (4, 2, 1, 1, 1, 9.0)
    assert s['worst'][0] == ('b', 'Walk', 9.0)
    assert F.percentile([1, 2, 3, 4], 50) == 2 and F.percentile([], 50) is None


if __name__ == '__main__':
    test_the_grid_runs_from_the_lowest_rate_to_the_highest()
    test_the_best_rate_is_the_one_with_the_least_slide_and_ties_go_nearer_one()
    test_the_verdict_and_the_summary()
    print('ok')


def test_the_markdown_has_a_line_for_a_kind_the_game_hops_at_that_pace():
    # a 'hops' row carries a pace and no stride (rows_for): the table line is the short one, not a KeyError on 'stride' (found on the 1.2.1 install)
    rows = [dict(key='nincada', clip='Run', recorded=0.6, pace=7.47, note='the game hops at this pace', verdict='hops')]
    summary = dict(bound_cm=6.0, rows=1, played=0, over=0, median_cm=None, p90_cm=None, worst_cm=None)
    text = F.markdown(rows, summary)
    assert '| nincada | Run |' in text and 'hops (the game hops at this pace)' in text
