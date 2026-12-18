"""The height step at every border between two outdoor maps, on the made files (BUG-ddda6afb): fast (heights only, no triangles), so the release check can run it.

usage: python -I tools/seam_steps.py [<assets folder that holds letsgo/scenery.json>] [--limit 0.02] [--json out.json]

For each border (56 on the line's world.json) it measures, on the cells open in both maps, the step a player's feet cross: at the cell's middle ("mid") and
along the whole cell in sixteenths of a tile ("along": the figure that counts: a ground that rises and falls inside a cell hides its step at the middle).
Prints the borders sorted by along, the counts over 0.01, 0.05, 0.10 and 0.25, and each border's height files' dates. Exit 1 when any border's along is
over --limit (default 0.02); 0 when none. Skipped (exit 0) when there is no imported world here."""
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, 'letsgo'))
import game_data  # noqa: E402
import world_gaps_report as r  # noqa: E402


def census(assets, world_path):
    world = json.load(open(world_path, encoding='utf-8'))
    scenery = json.load(open(os.path.join(assets, 'letsgo', 'scenery.json'), encoding='utf-8'))
    maps = {m['id']: m for m in world['maps']}
    outdoor = [m['id'] for m in world['maps'] if not m['indoor']]
    order = [i for i in r.RELEASED if i in outdoor] + [i for i in outdoor if i not in r.RELEASED]
    heights_of, dated = {}, {}
    for i in order:
        if i in scenery and scenery[i].get('heights'):
            p = os.path.join(assets, scenery[i]['heights'])
            heights_of[i] = r.Heights(json.load(open(p, encoding='utf-8')))
            dated[i] = time.strftime('%m-%d %H:%M', time.localtime(os.path.getmtime(p)))
    bases = r.spread_bases(maps, {i: h for i, h in heights_of.items() if h is not None})
    for i in order:
        if i not in heights_of:
            heights_of[i] = r.Flat(bases.get(i, 0.0))
    out = []
    for a, b, c in r.seam_plan(order, maps):
        s = r.seam(maps[a], maps[b], c, heights_of, lambda m, cell, d: 0.0, scenery)
        walk = [x for x in s['rows'] if x['open']]
        mid = max((abs(x['step']) for x in walk), default=0.0)
        worst = max(walk, key=lambda x: x['along'], default=None)
        out.append(dict(a=a, b=b, direction=s['direction'], open=len(walk), mid=round(mid, 3), along=worst['along'] if worst else 0.0,
                        at=[worst['a_tile'], worst['b_tile']] if worst else None, files=[dated.get(a, 'kit'), dated.get(b, 'kit')]))
    out.sort(key=lambda x: -x['along'])
    return out


def main(argv):
    args = [a for a in argv[1:] if not a.startswith('--')]
    limit = float(argv[argv.index('--limit') + 1]) if '--limit' in argv else 0.02
    if '--limit' in argv:
        args.remove(argv[argv.index('--limit') + 1])
    jpath = argv[argv.index('--json') + 1] if '--json' in argv else None
    if jpath:
        args.remove(jpath)
    assets = os.path.abspath(args[0] if args else os.path.join(ROOT, 'output', 'assets'))
    world_path = game_data.data_file('world.json', ROOT)
    if not os.path.exists(os.path.join(assets, 'letsgo', 'scenery.json')) or not os.path.exists(world_path):
        print('skipped: no imported world here (needs your own game files)')
        return 0
    rows = census(assets, world_path)
    if jpath:
        json.dump(rows, open(jpath, 'w', encoding='utf-8'), indent=1)
    print(f'{len(rows)} borders; along a cell, over 0.01: {sum(x["along"] > 0.01 for x in rows)}, 0.05: {sum(x["along"] > 0.05 for x in rows)}, '
          f'0.10: {sum(x["along"] > 0.10 for x in rows)}, 0.25: {sum(x["along"] > 0.25 for x in rows)} (limit {limit})')
    for x in rows:
        print(f'{x["along"]:5.2f} along, {x["mid"]:5.3f} mid, {x["open"]:3d} open  {x["a"]} -> {x["b"]} ({x["direction"]})  at {x["at"]}  files {x["files"][0]} / {x["files"][1]}')
    return 1 if any(x['along'] > limit for x in rows) else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
