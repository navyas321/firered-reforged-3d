"""The world gaps report on the real imported world (design WORLD-reads-as-it-plays, section 4, tests 1, 2, 3 and 5's
neighbours): needs data/world.json and the imported assets (the owner's files: run locally, never in CI; it says so
and passes when they are missing).

usage: python tools/test_world_gaps_assets.py [<assets folder that holds letsgo/scenery.json>]   (default: output/assets)

Over every imported outdoor map:
- no seam has a gap or a step over a hundredth of a tile on the cells open in both maps;
- every drawn door stands within a tenth of a tile of its entry tile's face;
- every map drawn by its own model lists its holes (the game draws ground there);
- no filler's centre lies within a house's or lab's ground footprint (the area model's drawn box, or the kit's prop);
- the lists (a) blocked tiles with a side nothing shows (invisible walls, D-260), (a') open tiles that look blocked, doors not known from the files, and
  ledges without a lip or a drop are no longer than tools/world_gaps_known.json says, and empty for any map it does
  not name: a map added later fails until it passes (since W2 only the kit maps' ledge drops are named);
- every kit door (world_fill.rs kit_doors) stands on its entry tile's face and faces the open tile it is walked in
  from, and an open entry tile has a wall on every free side face (WR-16);
- the owner's tiles by name: Pallet Town (11,0) and (11,1), Route 1 (22,31) and (23,31) show what blocks them, and
  the exit seam at x 12 and 13 is one level.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, 'letsgo'))
import game_data  # noqa: E402
import world_gaps_report as r  # noqa: E402


def report(assets):
    out = os.path.join(assets, '..', 'world-gaps-test.json')
    md = os.path.join(assets, '..', 'world-gaps-test.md')
    r.main(['--world', game_data.data_file('world.json', ROOT), '--assets', assets, '--out', md, '--json', out])
    return json.load(open(out, encoding='utf-8'))


def counts(m):
    # D-260: an invisible wall is a blocked cell with a side one meets it from that nothing drawn covers (wall_faces.py): none on any map.
    # No invisible walls: a blocked cell nothing drawn covers (report section (a)) is a gap on every map; the known list is empty.
    return dict(blocked_not_drawn=len(m['blocked_not_drawn']), invisible_walls=len({tuple(f['tile']) for f in m['faces']}), open_looks_blocked=len(m['open_looks_blocked']),
                doors_not_known=sum(1 for d in m['doors'] if not isinstance(d['door'], list)),
                ledges_without_lip=sum(1 for x in m['ledges'] if not x['lip']),
                ledges_without_drop=sum(1 for x in m['ledges'] if not x['stepped']),
                # The census (design VERMILION-harbour-fix): A walkable under water, D water drawn as land, E water under two seas, F walkable with
                # no Let's Go ground. Cells per class; a count that grows fails.
                **{f'census_{c}': sum(g['cells'] for g in m.get('census', {}).get(c, [])) for c in 'ADEF'})


SEAM_ALONG = 0.02       # the most a step may be anywhere along an open cell of a border between two outdoor maps


def check(rep, known, scenery, assets):
    bad = []
    for s in rep['seams']:
        for x in s['rows']:
            if x.get('open') and (abs(x['gap']) > 0.01 or abs(x['step']) > 0.01):
                bad.append(f"seam {s['a']} {x['a_tile']} -> {s['b']} {x['b_tile']}: gap {x['gap']}, step {x['step']}")
            # BUG-ddda6afb: the step along the whole cell (sixteenths of a tile), not at its middle alone: none a player's feet can feel on any of the 56 borders.
            if x.get('open') and x.get('along', 0) > SEAM_ALONG:
                bad.append(f"seam {s['a']} {x['a_tile']} -> {s['b']} {x['b_tile']}: step {x['along']} along the cell")
    for i, m in rep['maps'].items():
        for d in m['doors']:
            if isinstance(d['door'], list) and d['tiles_off'] > 0.1:
                bad.append(f"{i}: door of {d['tile']} {d['tiles_off']} tiles off its face")
            # W2: a kit door faces the open tile it is walked in from.
            if d.get('kit') and not d.get('approach_open'):
                bad.append(f"{i}: the kit door of {d['tile']} faces no open tile")
        # WR-16: an open entry tile is a porch: no side face with nothing beside it and no wall.
        for f in m.get('porch_free_faces', []):
            bad.append(f"{i}: the entry tile {f['tile']} has a free face to {f['side']} and no wall")
        have = counts(m)
        allowed = known.get(i, {})
        for k, n in have.items():
            if n > allowed.get(k, 0):
                bad.append(f"{i}: {k} {n} (known: {allowed.get(k, 0)})")
    for i, e in scenery.items():
        if not e.get('overlay'):
            h = json.load(open(os.path.join(assets, e['heights']), encoding='utf-8'))
            if 'holes' not in h:
                bad.append(f"{i}: drawn by its own model and its holes are not listed")
    # M1: no filler stands inside a building: its centre is never within a house's or lab's ground footprint, and a
    # bush's reach (world_fill.rs BUSH_REACH at its size) stays clear of it.
    for i, m in rep['maps'].items():
        for f in m['filled']:
            x, z = f.get('at', f['tile'])
            reach = f.get('reach', r.BUSH_REACH) * f.get('size', 1.0) if f['kind'] == 'bush' else 0.0   # a round_bush stands on its own cell, full size: M1 gives way to it (lead, 12-08)
            for b in m['buildings']:
                if r.box_gap(x, z, b) < reach - 1e-3 or (b[0] <= x <= b[1] and b[2] <= z <= b[3]):
                    bad.append(f"{i}: a {f['kind']} filler of {f['tile']} at {[x, z]} reaches into a building ({b})")
    # ... and the game's own input says so: under a building's footprint the height file's cover keeps a blocked cell
    # from a filler (world_fill.rs fills a blocked cell under half covered).
    for i, e in scenery.items():
        h = json.load(open(os.path.join(assets, e['heights']), encoding='utf-8'))
        m = rep['maps'][i]
        world = json.load(open(game_data.data_file('world.json', ROOT), encoding='utf-8'))
        fm = next(x for x in world['maps'] if x['id'] == i)
        sys.path.insert(0, os.path.join(HERE, 'letsgo'))
        import world_fit
        for x, z in sorted(world_fit.building_cells(fm, m['buildings'])):
            if fm['tiles'][z][x] == 'X' and h.get('cover') and h['cover'][z][x] < 0.5:
                bad.append(f"{i}: the game would stand a filler at {[x, z]}, a cell its building shows (cover {h['cover'][z][x]})")
    own = {(i, tuple(b['tile'])) for i, m in rep['maps'].items() for b in m['faces']}
    for spot in [('pallet', (11, 0)), ('pallet', (11, 1)), ('route1', (22, 31)), ('route1', (23, 31))]:
        if spot in own:
            bad.append(f"the owner's tile {spot} shows nothing")
    for s in rep['seams']:
        if (s['a'], s['b']) == ('pallet', 'route1'):
            for x in s['rows']:
                if x['a_tile'][0] in (12, 13) and (x['gap'] or x['step']):
                    bad.append(f"Pallet Town's exit at x {x['a_tile'][0]}: gap {x['gap']}, step {x['step']}")
    return bad


def main(argv):
    assets = os.path.abspath(argv[1] if len(argv) > 1 else os.path.join(ROOT, 'output', 'assets'))
    if not os.path.exists(os.path.join(assets, 'letsgo', 'scenery.json')) or not os.path.exists(game_data.data_file('world.json', ROOT)):
        print('skipped: no imported world here (needs your own game files)')
        return 0
    sys.path.insert(0, os.path.join(HERE, 'letsgo'))
    import scenery_kinds
    old = scenery_kinds.older_import(os.path.join(assets, 'letsgo'))
    if old:
        print('skipped:', old)
        return 0
    known = json.load(open(os.path.join(HERE, 'world_gaps_known.json'), encoding='utf-8'))['maps']
    scenery = json.load(open(os.path.join(assets, 'letsgo', 'scenery.json'), encoding='utf-8'))
    bad = check(report(assets), known, scenery, assets)
    for b in bad:
        print('FAIL', b)
    print('ok' if not bad else f'{len(bad)} failure(s)')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
