"""The walk report: for every person kind that stands or walks on the maps from Pallet Town to Pewter City (RED and the
rival with them) and every wild Pokemon kind that walks in the grass of the routes and the forest there, the recorded
clip_speed, the measured stride speed, the clip and rate FireRed's step gives, and how far a planted foot slides over
one tile step before (the clip and rate the game chose) and after (the rule: one clip for the movement, rate = ground
speed / stride speed).

    python -I tools/letsgo/stride_report.py --models <assets/models> --data <data dir> --people people-models.json
        [--out report.json] [--md report.md] [--before-models <assets/models of the older import>]

Reads the made models and the game's own data; starts no game.
"""
import argparse
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stride_speed as S  # noqa: E402

# The maps of the first ten areas up to Pewter City (the owner's scope: "up to the supported Pewter City").
SCOPE_MAPS = [
    'pallet', 'home', 'bedroom', 'rival_home', 'lab', 'route1',
    'viridian', 'viridian_mart', 'viridian_center', 'viridian_center_2f', 'viridian_house', 'viridian_school', 'viridian_gym',
    'route22', 'route22_gate_north', 'route2', 'route2_gate_south', 'route2_gate_north', 'route2_house', 'route2_gate_east',
    'viridian_forest',
    'pewter', 'pewter_gym', 'pewter_mart', 'pewter_center', 'pewter_center_2f', 'pewter_museum', 'pewter_museum_2f',
    'pewter_house1', 'pewter_house2',
]
GRASS_MAPS = ['route1', 'route2', 'route22', 'viridian_forest', 'viridian_city', 'pewter_city']
# The player's own models: RED walks and runs; the rival is a person like any other (he walks the same).
EXTRA_PEOPLE = ['red', 'tr0023_00_green', 'tr0019_00_combat']
WALK, RUN = S.WALK_CELLS_S, S.RUN_CELLS_S


def people_keys(data_dir, people_path):
    maps = json.load(open(os.path.join(data_dir, 'actors.json')))['maps']
    kinds = json.load(open(people_path))['kinds']
    keys = {}
    for m in SCOPE_MAPS:
        for o in (maps.get(m) or {}).get('objects', []):
            kind = kinds.get(o['graphics'].replace('OBJ_EVENT_GFX_', ''))
            if kind and kind.get('pack'):
                keys.setdefault(kind['pack'], []).append(m)
    return keys


def pokemon_keys(data_dir, manifest):
    enc = json.load(open(os.path.join(data_dir, 'encounters.json')))['encounters']
    have = {e['key'] for e in manifest}
    keys, missing = {}, []
    for m in GRASS_MAPS:
        for sl in ((enc.get(m) or {}).get('land') or {}).get('slots', []):
            k = sl['species'].lower().replace(' ', '').replace('.', '').replace("'", '')
            if k in have:
                keys.setdefault(k, set()).add(m)
            else:
                missing.append(sl['species'])
    return keys, sorted(set(missing))


def before(rec, g):
    """What the game does today at steady state at ground speed g: the clip by the speed against the midpoint of the
    recorded speeds, the rate g / recorded clamped 0.6..2.5."""
    w, r = rec[1], rec[2]
    run_from = (w * r) ** 0.5 if w > 0 and r > 0 else 5.3
    clip = 2 if g > run_from else 1
    native = rec[clip]
    rate = min(max(g / native, 0.6), 2.5) if native > 0 else 1.0
    return clip, rate


def row_for(rig_cache, models_dir, entry, pace, label):
    key = entry['key']
    path = os.path.join(models_dir, entry['file'].replace('models/', '', 1))
    rig = rig_cache.setdefault(key, S.Rig(path))
    rec = (entry.get('clip_speed') or [0, 0, 0]) + [0, 0, 0]
    out = dict(key=key, what=label, pace=round(pace, 3), recorded=[round(rec[1], 3), round(rec[2], 3)])
    measured = {}
    for i, clip in ((1, 'Walk'), (2, 'Run')):
        if clip in rig.clips and rig.feet():
            dur, _, paths = rig.foot_paths(clip)
            stride, _ = S.analyse(paths, dur)
            measured[i] = (stride, dur, paths)
    out['stride'] = [round(measured[i][0], 3) if i in measured and measured[i][0] else 0.0 for i in (1, 2)]
    if not rig.feet() or not any(out['stride']):
        out['note'] = 'no planted foot (flies, crawls or hovers): recorded speed kept, nothing to slide'
    # before
    bclip, brate = before(rec, pace)
    out['before'] = dict(clip='Walk' if bclip == 1 else 'Run', rate=round(brate, 2), slide_cm=None)
    if bclip in measured and measured[bclip][0]:
        _, dur, paths = measured[bclip]
        out['before']['slide_cm'] = round(S.slide_cm(paths, dur, pace, brate), 1)
    # after: the stride speeds when measured, else the recorded (the game's fallback)
    use = [out['stride'][0] or rec[1], out['stride'][1] or rec[2]]
    aclip, arate, listed = S.gait_for(use[0], use[1], pace)
    out['after'] = dict(clip='Walk' if aclip == 1 else 'Run', rate=round(arate, 2), listed=listed, slide_cm=None)
    if aclip in measured and measured[aclip][0]:
        _, dur, paths = measured[aclip]
        out['after']['slide_cm'] = round(S.slide_cm(paths, dur, pace, arate), 1)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--models', required=True)
    ap.add_argument('--data', required=True)
    ap.add_argument('--people', required=True)
    ap.add_argument('--out')
    ap.add_argument('--md')
    a = ap.parse_args()
    manifest = json.load(open(os.path.join(a.models, 'slice-models.json')))
    by_key = {e['key']: e for e in manifest}
    cache = {}
    rows = []
    people = people_keys(a.data, a.people)
    for k in EXTRA_PEOPLE:
        people.setdefault(k, ['(player / rival)'])
    for k in sorted(people):
        if k not in by_key:
            rows.append(dict(key=k, what='person', note='not in the manifest'))
            continue
        rows.append(row_for(cache, a.models, by_key[k], WALK, 'person walk 3.73'))
        if k == 'red':
            rows.append(row_for(cache, a.models, by_key[k], RUN, 'RED run 7.47'))
    mons, missing = pokemon_keys(a.data, manifest)
    for k in sorted(mons):
        e = by_key[k]
        rows.append(row_for(cache, a.models, e, float(e.get('roam_speed', 1.5)), 'wild walk %.2f' % float(e.get('roam_speed', 1.5))))
    if a.out:
        json.dump(dict(rows=rows, unmatched_species=missing), open(a.out, 'w'), indent=1)
    lines = ['| model | what | recorded W/R | stride W/R | before: clip, rate, slide cm | after: clip, rate, slide cm |', '|---|---|---|---|---|---|']
    worst, listed = 0.0, []
    for r in rows:
        if 'before' not in r:
            lines.append('| %s | %s | %s |' % (r['key'], r['what'], r.get('note')))
            continue
        b, af = r['before'], r['after']
        fmt = lambda x: 'n/a' if x['slide_cm'] is None else '%.1f' % x['slide_cm']
        lines.append('| %s | %s | %s / %s | %s / %s | %s %s %s | %s %s %s%s |' % (
            r['key'], r['what'], r['recorded'][0], r['recorded'][1], r['stride'][0], r['stride'][1],
            b['clip'], b['rate'], fmt(b), af['clip'], af['rate'], fmt(af), ' (listed)' if af['listed'] else ''))
        if af['slide_cm'] is not None:
            worst = max(worst, af['slide_cm'])
        if af['listed']:
            listed.append((r['key'], r['what'], af['rate']))
    lines.append('')
    lines.append('worst slide after: %.1f cm per tile step; listed (rate outside 0.6..2.5 for both clips): %s; species with no model: %s'
                 % (worst, listed, missing))
    text = '\n'.join(lines)
    if a.md:
        open(a.md, 'w', encoding='utf8').write(text)
    print(text)


if __name__ == '__main__':
    main()
