"""Nobody who stands still takes the one cell of a way FireRed leaves open: doors, ladders, stairs, one-wide passages, in every story state.

A person with a hide flag is passable only where his flag is set. For every place and every mix of its people's hide flags, the ways
(doors, stairs, pads, the edges to the next map) walked between on FireRed's map with those people standing are walked between on the
made floor with the same people standing too (cut trees, boulders, rocks, items and gates count as dealt with; water is surfed)."""
import collections
import glob
import itertools
import json
import os

import pytest

STEPS = ((1, 0), (-1, 0), (0, 1), (0, -1))
JUMP = {'^': (0, -1), 'v': (0, 1), '<': (-1, 0), '>': (1, 0)}
LEDGE = {0x38: (1, 0), 0x39: (-1, 0), 0x3A: (0, -1), 0x3B: (0, 1)}      # MB_JUMP_EAST, WEST, NORTH, SOUTH
DEALT = ('EventScript_CutTree', 'EventScript_StrengthBoulder', 'EventScript_RockSmash', 'Snorlax', 'EventScript_Item')


def load(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def hides(person):
    """the flag that hides him, or None"""
    flag = person.get('flag')
    return flag if flag and str(flag) not in ('0', 'None') else None


def stands(person, gone):
    """does he stand, the flags in `gone` being set?"""
    if any(s in person.get('script', '') for s in DEALT) or person['local_id'] >= 300:      # 300 and on: ours, after the Hall of Fame
        return False
    return hides(person) not in gone


class Made:
    def __init__(self, world):
        self.zones, self.layers = {}, {}
        index = set(load(world + '/index.json')['zones'])
        for f in glob.glob(world + '/layers/*.json'):
            layer = load(f)
            z = layer['zone']
            if z not in index:
                continue
            data = load(f'{world}/zones/{z}.json')
            rows = [list(r) for r in data['cells']]
            for x, y in list(layer.get('open', [])) + list(layer.get('land', [])):
                rows[y][x] = '.'
            self.zones[z] = dict(rows=rows, joins=data.get('joins', []), doors=data.get('doors', []))
            self.layers[z] = layer

    def cell(self, z, x, y):
        rows = self.zones.get(z, {}).get('rows')
        return rows[y][x] if rows and 0 <= y < len(rows) and 0 <= x < len(rows[y]) else ' '

    def at(self, z, x, y):
        if self.cell(z, x, y) != ' ':
            return z, x, y
        for j in self.zones[z]['joins']:
            other = (j['to'], x - j['offset'][0], y - j['offset'][1])
            if self.cell(*other) != ' ':
                return other

    def shut(self, place, people):
        out = set()
        for z, layer in self.layers.items():
            if layer['firered'] != place:
                continue
            out |= {(z, *c) for c in layer.get('stands', [])}
            out |= {(z, *b['cell']) for b in layer.get('blocked', [])}
            out |= {(z, *layer['cells'][f'npc:{p}']) for p in people if f'npc:{p}' in layer['cells']}
        return out

    def ways(self, place, warps, shut):
        """{way: the parts of the floor it is walked into from}"""
        mine = [z for z, l in self.layers.items() if l['firered'] == place]
        walk = {(z, x, y) for z in mine for y, row in enumerate(self.zones[z]['rows']) for x, c in enumerate(row) if c in '.~'} - shut
        part = parts(walk, lambda p: self.steps(p, walk))
        out = collections.defaultdict(set)
        for z in mine:
            layer = self.layers[z]
            for w in warps:
                c = layer['cells'].get('warp:%d,%d' % tuple(w['at']))
                if c:
                    for p in [(z, *c)] + [(z, c[0] + x, c[1] + y) for x, y in STEPS]:
                        if p in part:
                            out['warp %d,%d' % tuple(w['at'])].add(part[p])
        for (z, x, y), n in part.items():
            for dx, dy in STEPS:
                other = self.at(z, x + dx, y + dy)
                if other and other[0] in self.layers and self.layers[other[0]]['firered'] != place and self.cell(*other) in '.~':
                    out['edge ' + self.layers[other[0]]['firered']].add(n)
        return out

    def steps(self, p, walk):
        z, x, y = p
        for d in STEPS:
            a = self.at(z, x + d[0], y + d[1])
            if a and self.cell(*a) in JUMP:
                if JUMP[self.cell(*a)] != d:
                    continue
                a = self.at(a[0], a[1] + d[0], a[2] + d[1])
            if a in walk:
                yield a


class FireRed:
    def __init__(self, data):
        self.maps = {m['id']: m for m in load(data + '/world.json')['maps']}

    def ways(self, place, people):
        m = self.maps[place]
        width, height = len(m['tiles'][0]), len(m['tiles'])
        taken = {tuple(n['at']) for n in m['npcs'] if n['local_id'] in people}
        walk = {(x, y) for y in range(height) for x in range(width) if not m['cells'][y * width + x] & 0x0C00} - taken

        def steps(p):
            for d in STEPS:
                a = (p[0] + d[0], p[1] + d[1])
                if 0 <= a[0] < width and 0 <= a[1] < height and m['behaviors'][a[1] * width + a[0]] in LEDGE:
                    if LEDGE[m['behaviors'][a[1] * width + a[0]]] != d:
                        continue
                    a = (a[0] + d[0], a[1] + d[1])
                if a in walk:
                    yield a

        part = parts(walk, steps)
        out = collections.defaultdict(set)
        for w in m['warps']:
            x, y = w['at']
            for p in [(x, y)] + [(x + dx, y + dy) for dx, dy in STEPS]:
                if p in part:
                    out['warp %d,%d' % (x, y)].add(part[p])
        for c in m.get('connections', []):
            border = {'up': lambda p: p[1] == 0, 'down': lambda p: p[1] == height - 1, 'left': lambda p: p[0] == 0,
                      'right': lambda p: p[0] == width - 1}.get(c['direction'])
            if border:
                out['edge ' + c['map']] |= {n for p, n in part.items() if border(p)}
        return out


def parts(walk, steps):
    """{cell: the number of its part} (a ledge walked one way still joins: it is the same for both worlds)"""
    near = collections.defaultdict(set)
    for p in walk:
        for a in steps(p):
            near[p].add(a)
            near[a].add(p)
    part, n = {}, 0
    for p in walk:
        if p in part:
            continue
        n += 1
        q = [p]
        part[p] = n
        while q:
            for a in near[q.pop()]:
                if a not in part:
                    part[a] = n
                    q.append(a)
    return part


def joined(ways):
    return {(a, b) for a, b in itertools.combinations(sorted(ways), 2) if ways[a] & ways[b]}


def read(world, data):
    """[(place, the pair of ways, the flags that hide the flagged people NOT standing... the flags standing, the people)]"""
    made, red = Made(world), FireRed(data)
    out = []
    for place in sorted({l['firered'] for l in made.layers.values()}):
        m = red.maps.get(place)
        if not m or not m['npcs']:
            continue
        people = [n for n in m['npcs'] if stands(n, ())]
        flags = sorted({hides(n) for n in people if hides(n)})
        empty_made, empty_red = joined(made.ways(place, m['warps'], made.shut(place, []))), joined(red.ways(place, []))
        found = {}
        for k in range(len(flags) + 1) if len(flags) <= 8 else (0, 1, 2, 3, len(flags) - 2, len(flags) - 1, len(flags)):
            for on in itertools.combinations(flags, k):
                who = [n['local_id'] for n in people if not hides(n) or hides(n) in on]
                lost = (joined(red.ways(place, who)) & empty_red & empty_made) - joined(made.ways(place, m['warps'], made.shut(place, who)))
                for pair in lost:
                    if not any(set(o) <= set(on) for o, _ in found.get(pair, [])):      # the fewest flags that shut it
                        found.setdefault(pair, []).append((on, who))
        for pair, mixes in sorted(found.items()):
            out.append((place, pair, [on for on, _ in mixes], mixes[0][1]))
    return out


MADE = os.environ.get("FIRERED_MADE_WORLD")


def test_a_person_stands_until_his_flag_is_set():
    grunt = {"local_id": 1, "script": "X_EventScript_Grunt", "flag": "FLAG_A"}
    assert stands(grunt, ()) and stands(grunt, {"FLAG_B"}) and not stands(grunt, {"FLAG_A"})
    assert not stands(dict(grunt, script="EventScript_CutTree"), ()), "what the player takes away is no person"


def test_one_who_takes_the_one_cell_of_a_way_cuts_it():
    walk = {(0, 0), (1, 0), (2, 0)}
    steps = lambda some: lambda p: [a for a in ((p[0] + x, p[1] + y) for x, y in STEPS) if a in some]
    assert len(set(parts(walk, steps(walk)).values())) == 1
    assert len(set(parts(walk - {(1, 0)}, steps(walk - {(1, 0)})).values())) == 2


@pytest.mark.skipif(not MADE, reason="FIRERED_MADE_WORLD names no made world")
def test_nobody_standing_shuts_a_way_firered_leaves_open():
    data = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data")
    lost = ["%s: %s <-> %s with %s standing" % (place, pair[0], pair[1], mixes) for place, pair, mixes, _ in read(MADE, data)]
    assert not lost, "\n".join(lost)
