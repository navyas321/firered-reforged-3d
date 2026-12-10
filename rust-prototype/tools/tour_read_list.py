#!/usr/bin/env python3
"""Map-tour read list and contact sheets (nothing listed by hand).

  tour_read_list.py list  [--world W] [--out tour-read-list.json] [--batch 12]
      Every map a player can reach, from data/world.json: the bedroom, the FLY / whiteout places and the ferry
      ports, then every map a warp or a connection leads into (the same rule as playtest.ps1 Get-ReachableMaps,
      so batch N covers the tour's maps N*batch .. N*batch+batch-1). Each row: id, name, kind (outdoor | room |
      cave | sevii), batch, hops from Pallet (null when only the ferry reaches it).
  tour_read_list.py sheets --tour DIR [DIR ...] [--list tour-read-list.json] --out OUT
      Turns tour output (tour-<map>-{n,e,s,w,top}.png in the tour folders, tour-result.json beside them) into one
      contact sheet per map (four views plus the overhead and the name) in OUT/batch-NN/, and OUT/batch-NN/INDEX.md
      for the reader, with the map's warp gaps from tour-result.json and any map with a missing picture.
"""
import argparse, json, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'letsgo'))
import game_data  # noqa: E402
from collections import deque

CAVE_WORDS = ('cave', 'tunnel', 'mt_', 'mount', 'ruin', 'dungeon', 'path', 'cavern', 'basement', 'power_plant', 'seafoam',
              'victory_road', 'rock_tunnel', 'diglett', 'altering', 'icefall', 'lost_cave', 'berry_forest', 'tanoby', 'canyon')


def load(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def kind_of(m, sevii):
    mid = m['id']
    if sevii:
        return 'sevii'
    if m.get('map_type') == 'MAP_TYPE_UNDERGROUND' or any(w in mid for w in CAVE_WORDS):
        return 'cave'
    if m.get('indoor') or m.get('map_type') == 'MAP_TYPE_INDOOR':
        return 'room'
    return 'outdoor'


def bfs(by_id, roots, blocked=()):
    seen, order = {}, deque()
    for r in roots:
        if r in by_id and r not in seen:
            seen[r] = 0
            order.append(r)
    while order:
        cur = order.popleft()
        m = by_id[cur]
        for n in [w['map'] for w in m.get('warps', [])] + [c['map'] for c in m.get('connections', [])]:
            if n in by_id and n not in seen and n not in blocked:
                seen[n] = seen[cur] + 1
                order.append(n)
    return seen


def build_list(world, batch):
    by_id = {m['id']: m for m in world['maps']}
    harbours = {i for i in by_id if i.endswith('_harbor')}
    roots = ['bedroom']
    for r in world.get('respawns', []):
        roots += [r.get('map'), r.get('fly_map')]
    roots += sorted(harbours)
    reach = bfs(by_id, [r for r in roots if r])
    # What the walking player gets from Pallet without the ferry: the rest is the Sevii Islands.
    walk = bfs(by_id, ['pallet'], blocked=harbours)
    walk.update(bfs(by_id, ['bedroom'], blocked=harbours))
    rows = []
    for i, mid in enumerate(sorted(reach)):
        m = by_id[mid]
        sevii = mid not in walk
        rows.append({'id': mid, 'name': m.get('name', mid), 'kind': kind_of(m, sevii), 'batch': i // batch,
                     'hops_from_pallet': walk.get(mid), 'warps': len(m.get('warps', [])),
                     'connections': len(m.get('connections', []))})
    return rows


def cmd_list(a):
    rows = build_list(load(a.world), a.batch)
    n = max(r['batch'] for r in rows) + 1
    out = {'generated_from': os.path.basename(a.world), 'batch_size': a.batch, 'maps': len(rows), 'batches': n, 'rows': rows}
    with open(a.out, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(out, f, indent=2)
    kinds = {}
    for r in rows:
        kinds[r['kind']] = kinds.get(r['kind'], 0) + 1
    print(f"{len(rows)} maps in {n} batches of {a.batch}: {kinds} -> {a.out}")


def sheet(files, name, out):
    from PIL import Image, ImageDraw
    tw, th = 640, 360
    img = Image.new('RGB', (3 * tw, 2 * th), 'black')
    d = ImageDraw.Draw(img)
    views = ('n', 'e', 's', 'w', 'top')
    for i, v in enumerate(views):
        x, y = (i % 3) * tw, (i // 3) * th
        try:
            with Image.open(files[v]) as p:
                img.paste(p.convert('RGB').resize((tw, th), Image.LANCZOS), (x, y))
        except Exception:
            pass
        d.text((x + 6, y + 4), f'{name} {v}', fill=(255, 255, 0))
    d.text((2 * tw + 20, th + 150), name, fill=(255, 255, 255))
    os.makedirs(os.path.dirname(out), exist_ok=True)
    img.save(out, 'JPEG', quality=88)


def cmd_sheets(a):
    rows = load(a.list)['rows']
    found, gaps = {}, {}
    for d in a.tour:
        for dp, _, fs in os.walk(d):
            for f in fs:
                if f.startswith('tour-') and f.endswith('.png'):
                    stem = f[5:-4]
                    mp, _, v = stem.rpartition('-')
                    if v in ('n', 'e', 's', 'w', 'top'):
                        found.setdefault(mp, {})[v] = os.path.join(dp, f)
                if f == 'tour-result.json':
                    try:
                        for g in load(os.path.join(dp, f)).get('warp_gaps', []) or []:
                            gaps.setdefault(g.get('map') if isinstance(g, dict) else str(g).split()[0], []).append(g)
                    except Exception:
                        pass
    index = {}
    for r in rows:
        files = found.get(r['id'], {})
        b = f"batch-{r['batch']:02d}"
        miss = [v for v in ('n', 'e', 's', 'w', 'top') if v not in files]
        ok = not miss
        if ok:
            sheet(files, r['id'], os.path.join(a.out, b, f"{r['id']}.jpg"))
        index.setdefault(b, []).append((r, ok, miss, gaps.get(r['id'], [])))
    for b, items in sorted(index.items()):
        lines = [f'# {b}: {len(items)} maps', '', 'Read each sheet: top row n, e, s; bottom row w, overhead, name.',
                 'Look for flat sky, missing ground, floating props, a missing or wrong door marker, odd walls.', '',
                 '| map | kind | sheet | warp gaps |', '|---|---|---|---|']
        for r, ok, miss, g in items:
            sh = f"{r['id']}.jpg" if ok else 'MISSING: ' + ','.join(miss)
            lines.append(f"| {r['id']} ({r['name']}) | {r['kind']} | {sh} | {len(g) or ''} |")
        os.makedirs(os.path.join(a.out, b), exist_ok=True)
        with open(os.path.join(a.out, b, 'INDEX.md'), 'w', encoding='utf-8', newline='\n') as f:
            f.write('\n'.join(lines) + '\n')
    tot = sum(1 for v in index.values() for it in v if it[1])
    print(f'{tot}/{len(rows)} sheets in {a.out}')


def main():
    ap = argparse.ArgumentParser()
    sp = ap.add_subparsers(dest='cmd', required=True)
    l = sp.add_parser('list')
    l.add_argument('--world', default=game_data.data_file('world.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')))
    l.add_argument('--out', default='tour-read-list.json')
    l.add_argument('--batch', type=int, default=12)
    s = sp.add_parser('sheets')
    s.add_argument('--tour', nargs='+', required=True)
    s.add_argument('--list', default='tour-read-list.json')
    s.add_argument('--out', required=True)
    a = ap.parse_args()
    {'list': cmd_list, 'sheets': cmd_sheets}[a.cmd](a)


if __name__ == '__main__':
    main()
