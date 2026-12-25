"""Foot slide of every made model's Walk and Run clip, as the game plays them (0.18.0: "Let's Go's real Walk clip, tuned until the
feet don't slide"). This is the measurement that comes BEFORE any tuning: it says, per model and per clip, how far a planted foot
slides over one tile step today, what playback rate would slide least, and which models and clips are over the bound. Nothing is
tuned or written back; the numbers are the evidence a tuning is chosen from.

    python -I tools/letsgo/foot_slide.py <assets/models folder or slice-models.json> [--out foot-slide.json] [--md foot-slide.md]
        [--keys a,b] [--bound CM] [--grid-step 0.05] [--strict]

Reads the made models and the manifest only; starts no game. It is a heavy run (a slide is measured at every rate of the grid for
every clip of every model): run it hidden, on the PC, under the shared machine's lock, for example from a Windows shell

    powershell -WindowStyle Hidden -Command "python -I tools/letsgo/foot_slide.py <models> --out foot-slide.json --md foot-slide.md"

WHAT "PLANTED" MEANS HERE (0.17.1, stride_speed.foot_stances; the metric, the stride speed, the warp and the foot plan all use that one
function): a foot is planted only in the clip's STANCE, the one stretch of the cycle in which the foot is level, down at its lowest and
carried BACKWARD by the ground (height near its lowest AND vertical speed near zero AND not travelling forward). A swing foot that skims
the ground is low and level but travels forward, so it is not planted and adds no slide. Slide is measured over the stance only. Numbers
made before 0.17.1 (proof-0170) counted the skimming swing and are not comparable with these.

What a row holds (one per model and clip that has a planted foot):
  pace          the ground speed it is measured at (cells, metres, a second): FireRed's walk for a Walk clip and a person, its run
                for a Run clip, the manifest's roam_speed for a wild Pokemon's walk
  recorded      the speed the importer recorded for the clip (the Origin bone's travel in the source clip)
  stride        the measured stride speed (stride_speed.analyse): the ground speed at which a planted foot stays put at rate 1
  game_clip     the clip the game picks at that pace (stride_speed.gait_for, mirroring src/gait.rs), game_rate its rate
  slide_game    the slide in cm over one tile step when this clip plays at game_rate (None when the game picks the other clip)
  slide_ideal   the slide at the rate pace / stride (the rate that would hold the feet still if the clip were a pure cycle)
  best_rate     the rate of the grid with the least slide, slide_best that slide
  verdict       'ok' (slide_game within the bound), 'over' (above it), 'unused' (the game picks the other clip) or 'unmeasured'
"""
import argparse
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

# The same bound as the walk report (stride_speed.SLIDE_BOUND_CM), restated so the pure helpers need no numpy.
DEFAULT_BOUND_CM = 6.0
RATE_FROM, RATE_TO = 0.6, 2.5


def rate_grid(step, lo=RATE_FROM, hi=RATE_TO):
    """The playback rates tried, lo to hi inclusive in steps of `step`."""
    n = int(round((hi - lo) / step))
    return [round(lo + i * step, 4) for i in range(n + 1)]


def best_rate(slide_at, rates):
    """(rate, slide) of the least slide over `rates`; ties go to the rate nearer 1. `slide_at(rate)` is a number or None
    (None rates are skipped); (None, None) when every rate is None."""
    best = None
    for r in rates:
        s = slide_at(r)
        if s is None:
            continue
        key = (round(s, 6), abs(math.log(r)))
        if best is None or key < best[0]:
            best = (key, r, s)
    return (None, None) if best is None else (best[1], best[2])


def verdict(row, bound):
    if row.get('slide_game') is None and row.get('game_clip') != row.get('clip'):
        return 'unused' if row.get('stride') else 'unmeasured'
    if row.get('slide_game') is None:
        return 'unmeasured'
    return 'ok' if row['slide_game'] <= bound else 'over'


def verdict_after(row, bound):
    """The verdict with the warp: 'ok' or 'over' by `slide_after`; the others as they were."""
    v = row.get('verdict')
    if v not in ('ok', 'over') or row.get('slide_after') is None:
        return v
    return 'ok' if row['slide_after'] <= bound else 'over'


def percentile(values, p):
    """The p-th percentile (0 to 100) of a list by nearest rank; None for an empty list."""
    v = sorted(values)
    if not v:
        return None
    return v[min(len(v) - 1, max(0, int(math.ceil(p / 100.0 * len(v))) - 1))]


def summarise(rows, bound):
    """Counts and the worst rows over the measured ones (those the game plays)."""
    played = [r for r in rows if r.get('verdict') in ('ok', 'over')]
    slides = [r['slide_game'] for r in played]
    return dict(
        rows=len(rows), played=len(played), over=sum(1 for r in played if r['verdict'] == 'over'),
        unused=sum(1 for r in rows if r.get('verdict') == 'unused'),
        unmeasured=sum(1 for r in rows if r.get('verdict') == 'unmeasured'),
        bound_cm=bound, median_cm=percentile(slides, 50), p90_cm=percentile(slides, 90), worst_cm=max(slides) if slides else None,
        worst=[(r['key'], r['clip'], r['slide_game']) for r in sorted(played, key=lambda r: -r['slide_game'])[:20]],
        warped=sum(1 for r in played if r.get('warped')),
        over_after=sum(1 for r in played if verdict_after(r, bound) == 'over'),
        worst_after_cm=max((r['slide_after'] for r in played if r.get('slide_after') is not None), default=None),
        over_ik=sum(1 for r in played if (r.get('slide_ik') if r.get('slide_ik') is not None else r.get('slide_after') or 0) > bound),
        worst_ik_cm=max((r['slide_ik'] for r in played if r.get('slide_ik') is not None), default=None),
    )


def hops_at(entry, pace):
    """Whether the game hops this kind at `pace` instead of playing a clip (its `hop_over`, gait.rs hops): such a pace is not measured."""
    over = entry.get('hop_over') or 0
    return bool(over) and pace is not None and pace + 0.01 >= over


def pace_for(entry, clip, S):
    """The ground speed a clip is measured at: a person's walk and run are FireRed's own step speeds; a wild Pokemon's walk is its
    manifest roam_speed (a Pokemon has no Run row)."""
    if 'roam_speed' in entry:
        return float(entry['roam_speed']) if clip == 'Walk' else None
    return S.WALK_CELLS_S if clip == 'Walk' else S.RUN_CELLS_S


def rows_for(models_dir, entry, step, S, bound=DEFAULT_BOUND_CM):
    """The rows of one manifest entry (one per Walk or Run clip that exists)."""
    path = entry['file'] if os.path.isabs(entry['file']) else os.path.join(models_dir, entry['file'].replace('models/', '', 1))
    if not os.path.exists(path):
        return [dict(key=entry['key'], clip='-', note='the model file is not there', verdict='unmeasured')]
    rig = S.Rig(path)
    recorded = (entry.get('clip_speed') or [0, 0, 0]) + [0, 0, 0]
    measured = {}
    for idx, clip in ((1, 'Walk'), (2, 'Run')):
        if clip in rig.clips and rig.feet():
            dur, _, paths = rig.foot_paths(clip)
            stride, _ = S.analyse(paths, dur)
            measured[clip] = (idx, dur, paths, stride)
    out = []
    rates = rate_grid(step)
    for idx, clip in ((1, 'Walk'), (2, 'Run')):
        row = dict(key=entry['key'], clip=clip, recorded=round(recorded[idx], 3))
        pace = pace_for(entry, clip, S)
        if hops_at(entry, pace):
            row.update(pace=round(pace, 3), note='the game hops at this pace', verdict='hops')
            out.append(row)
            continue
        if clip not in measured or not measured[clip][3] or pace is None:
            row.update(note='no planted foot' if clip in measured else ('no clip' if clip not in rig.clips else 'not walked'), verdict='unmeasured')
            out.append(row)
            continue
        _, dur, paths, stride = measured[clip]
        # The clip and rate the game picks for this model at this pace, from both stride speeds (the recorded one where unmeasured).
        walk = (measured.get('Walk') or (0, 0, 0, 0))[3] or recorded[1]
        run = (measured.get('Run') or (0, 0, 0, 0))[3] or recorded[2]
        game_idx, game_rate, listed = S.gait_for(walk, run, pace, edges=entry.get('clip_rate'))
        # A bound (gait.rs): the part with a foot down plays at the rate that stands it, and only that part has a planted point.
        air = (entry.get('clip_air') or [None, None, None])[idx]
        lengths = entry.get('clip_s') or [0, 0, 0]
        if game_idx == idx and air and S.bounds_at(pace, lengths[idx], stride, S.air_share(air)):
            game_rate = pace / stride
        row.update(pace=round(pace, 3), stride=round(stride, 3), game_clip='Walk' if game_idx == 1 else 'Run', game_rate=round(game_rate, 3), listed=listed)
        row['slide_game'] = round(S.slide_cm(paths, dur, pace, game_rate), 2) if game_idx == idx else None
        # The same clip played through its warp (stride_speed.choose_warp: only a clip that slides over the bound as it is has one).
        warp = S.choose_warp(paths, dur, bound)
        row['warped'] = bool(warp)
        row['slide_after'] = row['slide_game']
        if warp and game_idx == idx:
            row['slide_after'] = round(S.slide_cm_warped(paths, dur, pace, game_rate, S.gains_of_knots(warp['knots'])), 2)
        # Try 2: the planted foot's sole held where it came down through each leg's stance (stride_speed.planted_paths: two-bone legs,
        # blended in over RAMP_S), on top of the warp where the clip has one. Measured for the clips the game plays that slide over the bound.
        row['slide_ik'] = row['slide_after']
        if game_idx == idx and row['slide_after'] is not None and row['slide_after'] > bound:
            plan = S.foot_plan(rig, clip, paths, dur)
            gains = S.gains_of_knots(warp['knots']) if warp else S.np.ones(S.SAMPLES)
            if plan:
                held, rep = S.planted_paths(paths, rig, clip, plan, dur, pace, game_rate, gains)
                held_cm = S.slide_cm_warped(held, dur, pace, game_rate, gains)
                row['slide_ik'] = round(held_cm, 2) if held_cm is not None else row['slide_after']
                row['ik_legs'], row['ik_short'], row['ik_stretch_pct'], row['ik_flip_deg'] = len(plan), rep['short'], round(100 * rep['stretch'], 1), round(rep['flip_deg'], 1)
        ideal = pace / stride
        row['ideal_rate'] = round(ideal, 3)
        row['slide_ideal'] = round(S.slide_cm(paths, dur, pace, ideal), 2) if 0.1 <= ideal <= 10 else None
        r, s = best_rate(lambda rate: S.slide_cm(paths, dur, pace, rate), rates)
        row['best_rate'], row['slide_best'] = r, None if s is None else round(s, 2)
        out.append(row)
    return out


def markdown(rows, summary):
    lines = ['# Foot slide per model and clip', '',
             'Bound %.1f cm over one tile step. %d rows, %d played by the game, %d over the bound; median %s cm, 90th percentile %s cm, worst %s cm. '
             'Through the warp (%s clips warped): %s over the bound, worst %s cm. With the foot held as well: %s over, worst %s cm. '
             % (summary['bound_cm'], summary['rows'], summary['played'], summary['over'], summary['median_cm'], summary['p90_cm'], summary['worst_cm'],
                summary.get('warped'), summary.get('over_after'), summary.get('worst_after_cm'), summary.get('over_ik'), summary.get('worst_ik_cm')), '',
             '| model | clip | pace | recorded | stride | game clip, rate | slide (game) | ideal rate, slide | best rate, slide | verdict | warped, slide after |',
             '|---|---|---|---|---|---|---|---|---|---|---|']
    order = {'over': 0, 'ok': 1, 'unused': 2, 'unmeasured': 3}
    for r in sorted(rows, key=lambda r: (order.get(r.get('verdict'), 4), -(r.get('slide_game') or 0), r['key'])):
        if 'stride' not in r:      # no pace (a clip not measured) or no stride (a kind the game hops at its pace): the short line
            lines.append('| %s | %s | | | | | | | | %s (%s) |' % (r['key'], r['clip'], r.get('verdict'), r.get('note', '')))
            continue
        lines.append('| %s | %s | %.2f | %s | %s | %s %.2f%s | %s | %s %s | %s %s | %s | %s %s %s |' % (
            r['key'], r['clip'], r['pace'], r['recorded'], r['stride'], r['game_clip'], r['game_rate'], ' (listed)' if r.get('listed') else '',
            r['slide_game'], r['ideal_rate'], r['slide_ideal'], r['best_rate'], r['slide_best'], r['verdict'],
            'warped' if r.get('warped') else 'as is', r.get('slide_after'), verdict_after(r, summary['bound_cm'])) +
            (' ik %s (legs %s, short %s, stretch %s%%, flip %s deg)' % (r['slide_ik'], r['ik_legs'], r['ik_short'], r['ik_stretch_pct'], r['ik_flip_deg']) if 'ik_legs' in r else ''))
    return '\n'.join(lines) + '\n'


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument('models', help='the assets/models folder, or its slice-models.json')
    ap.add_argument('--out')
    ap.add_argument('--md')
    ap.add_argument('--keys', help='only these model keys, comma separated')
    ap.add_argument('--bound', type=float, default=DEFAULT_BOUND_CM)
    ap.add_argument('--grid-step', type=float, default=0.05)
    ap.add_argument('--strict', action='store_true', help='exit 1 when any played clip is over the bound')
    a = ap.parse_args(argv)
    import stride_speed as S  # numpy lives there: the helpers above stay importable without it
    manifest_path = a.models if a.models.endswith('.json') else os.path.join(a.models, 'slice-models.json')
    models_dir = os.path.dirname(manifest_path)
    entries = json.load(open(manifest_path, encoding='utf-8'))
    keys = set(a.keys.split(',')) if a.keys else None
    rows = []
    for e in entries:
        if keys and e['key'] not in keys:
            continue
        for row in rows_for(models_dir, e, a.grid_step, S, a.bound):
            row['verdict'] = verdict(row, a.bound) if 'verdict' not in row else row['verdict']
            rows.append(row)
        print('measured', e['key'], file=sys.stderr, flush=True)
    summary = summarise(rows, a.bound)
    if a.out:
        json.dump(dict(summary=summary, rows=rows), open(a.out, 'w', encoding='utf-8'), indent=1)
    text = markdown(rows, summary)
    if a.md:
        open(a.md, 'w', encoding='utf-8').write(text)
    print(text)
    return 1 if a.strict and summary['over'] else 0


if __name__ == '__main__':
    sys.exit(main())
