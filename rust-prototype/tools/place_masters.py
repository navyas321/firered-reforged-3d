"""Choose the cell each Master Trainer stands on (0.25.0 MT-2): writes `at` and `facing` into master-trainers.json.

usage: python tools/place_masters.py            (reads data/world.json and data/actors.json, made by the importers)

The cells follow the rules src/own_scenes.rs tests for every own person (every_own_person_stands_where_it_blocks_nothing):
a walkable cell no other person, door, sign, trigger or hidden item holds; the cell in front of it is walkable and free; the
person never cuts the map's open ground (the cells reached from the front with and without her differ by her own cell
alone) nor a way out (a door or a connection's edge); no person of FireRed's who walks has the cell in its movement range.
Beyond that it prefers plain ground (no grass, no special tile), keeps two cells from the map's edge and from any door,
and stands each map's trainers at least four cells apart. A pending map (stretch 8's Route 23 and Victory Road, not in this
tree's world) keeps `at` null until it lands. Running it again moves nobody who stands on a good cell already.
"""
import json, os, sys, collections

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools', 'letsgo'))
import game_data  # noqa: E402
FILE = os.path.join(ROOT, 'master-trainers.json')
STEPS = ((0, -1), (0, 1), (-1, 0), (1, 0))
FACING = {'north': (0, -1), 'south': (0, 1), 'west': (-1, 0), 'east': (1, 0)}
WALKERS = {0x02, 0x50, 0x03, 0x04, 0x05, 0x06, 0x19, 0x1a, 0x1b, 0x1c, 0x25, 0x28, 0x29, 0x2f, 0x34}


class Map:
    def __init__(self, m, objects):
        self.id = m['id']
        self.w, self.h = len(m['tiles'][0]), len(m['tiles'])
        self.cells, self.m = m['cells'], m
        self.encounter = m.get('encounter_types') or []
        self.behaviors = m.get('behaviors') or []
        self.held = {tuple(n['at']) for n in m['npcs']} | {tuple(w['at']) for w in m['warps']} | {tuple(s['at']) for s in m['signs']}
        self.held |= {tuple(c['at']) for c in m['coords']} | {tuple(h['at']) for h in m['hidden_items']}
        self.objects = objects
        self.held |= {tuple(o['at']) for o in objects}
        self.warps = [tuple(w['at']) for w in m['warps']]
        self.walkers = [o for o in objects if o.get('movement') in WALKERS and not o.get('when')]

    def walk(self, c):
        x, y = c
        return 0 <= x < self.w and 0 <= y < self.h and ((self.cells[y * self.w + x] >> 10) & 3) == 0

    def flood(self, start, shut=None):
        seen, todo = {start}, [start]
        while todo:
            c = todo.pop()
            for d in STEPS:
                n = (c[0] + d[0], c[1] + d[1])
                if self.walk(n) and n != shut and n not in seen:
                    seen.add(n)
                    todo.append(n)
        return seen

    def edges(self):
        out = []
        for c in self.m['connections']:
            d = c['direction']
            if d == 'up':
                cells = [(x, 0) for x in range(self.w)]
            elif d == 'down':
                cells = [(x, self.h - 1) for x in range(self.w)]
            elif d == 'left':
                cells = [(0, y) for y in range(self.h)]
            else:
                cells = [(self.w - 1, y) for y in range(self.h)]
            out.append(cells)
        return out

    def plain(self, c):
        i = c[1] * self.w + c[0]
        return (not self.encounter or self.encounter[i] == 0) and (not self.behaviors or self.behaviors[i] == 0)

    def good(self, cell, facing, strict):
        if not self.walk(cell) or cell in self.held:
            return False
        front = (cell[0] + FACING[facing][0], cell[1] + FACING[facing][1])
        if not self.walk(front) or front in self.held:
            return False
        if strict and not (self.plain(cell) and 2 <= cell[0] < self.w - 2 and 2 <= cell[1] < self.h - 2 and all(abs(cell[0] - w[0]) + abs(cell[1] - w[1]) > 2 for w in self.warps)):
            return False
        for o in self.walkers:
            rx, ry = o.get('range', [0, 0])
            if (rx == 0 or abs(cell[0] - o['at'][0]) <= rx) and (ry == 0 or abs(cell[1] - o['at'][1]) <= ry):
                return False
        open_, shut = self.flood(front), self.flood(front, cell)
        if cell not in open_ or len(open_) != len(shut) + 1:
            return False
        reached = lambda s, c: c in s or any((c[0] + d[0], c[1] + d[1]) in s for d in STEPS)
        ways = list(self.warps)
        for edge in self.edges():
            if any(e in open_ for e in edge) and not any(e in shut for e in edge):
                return False
            ways += [e for e in edge if e in open_]
        if not any(reached(open_, w) for w in ways):
            return False
        return all(not reached(open_, w) or reached(shut, w) or w == cell for w in ways)


def main():
    world = {m['id']: m for m in json.load(open(game_data.data_file('world.json', ROOT), encoding='utf-8'))['maps']}
    actors = json.load(open(game_data.data_file('actors.json', ROOT), encoding='utf-8'))['maps']
    own = json.load(open(os.path.join(ROOT, 'own-scenes.json'), encoding='utf-8')).get('people', [])
    data = json.load(open(FILE, encoding='utf-8'))
    rows = data['battlers'] + data['show_me']
    by_map = collections.defaultdict(list)
    for r in rows:
        by_map[r['map']].append(r)
    missing = []
    for mid, group in sorted(by_map.items()):
        if mid not in world:
            for r in group:
                r['at'] = None
                if not r.get('pending'):
                    missing.append((mid, r['kind']))
            continue
        objects = list(actors.get(mid, {}).get('objects', []))
        objects += [{'at': p['at'], 'local_id': p['local_id']} for p in own if p['map'] == mid]
        m = Map(world[mid], objects)
        spawn = tuple(m.m['spawn'])
        main_ground = m.flood(next((c for c in [spawn] + [(w[0], w[1] + 1) for w in m.warps] if m.walk(c)), spawn))
        placed = []
        for r in group:
            # stay where a good cell already holds her
            if r.get('at') and tuple(r['at']) in main_ground and all(abs(r['at'][0] - p[0]) + abs(r['at'][1] - p[1]) >= 4 for p in placed):
                if m.good(tuple(r['at']), r['facing'], False):
                    placed.append(tuple(r['at']))
                    m.held.add(tuple(r['at']))
                    continue
            choice = None
            for strict, gap in ((True, 4), (True, 3), (False, 3), (False, 2), (False, 1)):
                cells = sorted(main_ground, key=lambda c: (abs(c[0] - m.w // 2) + abs(c[1] - m.h // 2), c))
                for c in cells:
                    if any(abs(c[0] - p[0]) + abs(c[1] - p[1]) < gap for p in placed):
                        continue
                    for facing in ('south', 'north', 'west', 'east'):
                        if m.good(c, facing, strict):
                            choice = (c, facing)
                            break
                    if choice:
                        break
                if choice:
                    break
            if not choice:
                missing.append((mid, r['kind']))
                r['at'] = None
                continue
            r['at'], r['facing'] = list(choice[0]), choice[1]
            placed.append(choice[0])
            m.held.add(choice[0])
    with open(FILE, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(data, f, indent=1, ensure_ascii=True)
        f.write('\n')
    print('placed', sum(1 for r in rows if r.get('at')), 'of', len(rows), '; pending', sum(1 for r in rows if r.get('pending')))
    if missing:
        print('NO CELL FOUND for', missing)
        raise SystemExit(1)


if __name__ == '__main__':
    main()
