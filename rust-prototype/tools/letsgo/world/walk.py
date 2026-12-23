"""Wave 1's done-when: from the start, by the walked cells alone, which zones does one come to with every layer off? A path over each
zone's grid from the cell one arrives on to its ways out; over doors (pads are doors), joins and ledges; water is surfed.

    python -m world.walk <world folder>      (from tools/letsgo; 0 when nothing is unreached beyond what is expected)"""
import collections
import json
import os
import re
import sys

JUMPS = {'^': (0, -1), 'v': (0, 1), '<': (-1, 0), '>': (1, 0)}
# the zones Let's Go opens by something that is no door, join or pad, and what of ours will open each
EXPECTED = [
    (r'gogo_park\d+|gogo_play\d+|safari001_\d+', "GO Park's meadow: no way in or out in the files; opened by the layer that gives it to the Safari Zone"),
    (r't006r03(0[2-9]|1\d|2\d)', 'a cabin of the ship: entered from the dock by a script, not a door; the FireRed layer boards the S.S. Anne'),
]
# the zones one comes to and cannot leave by the files alone, and what of ours will let one out
SHUT = [
    (r't010champ07', 'the Hall of Fame: no exit in the files; the ending script of the FireRed layer takes one home'),
    (r's001r0101', "GO Park's house: its way out names no zone; the layer that gives it to the Safari Zone leads back to town008"),
]


def steps(zones, name, x, z):
    """The places one step leads to from (name, x, z)."""
    zone = zones[name]

    def cell(n, cx, cz):
        g = zones[n]
        return g['cells'][cz][cx] if 0 <= cz < g['height'] and 0 <= cx < g['width'] else ' '

    for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        nx, nz = x + dx, z + dz
        kind = cell(name, nx, nz)
        if kind in '.~':
            yield name, nx, nz
        elif kind in JUMPS and JUMPS[kind] == (dx, dz) and cell(name, nx + dx, nz + dz) in '.~':
            yield name, nx + dx, nz + dz
        elif kind == ' ':
            for j in zone['joins']:
                if j['to'] in zones:
                    ox, oz = j['offset']
                    if cell(j['to'], nx - ox, nz - oz) in '.~':
                        yield j['to'], nx - ox, nz - oz
    for d in zone['doors']:
        if d['to'] in zones and [x, z] in d['cells']:
            yield d['to'], d['arrive'][0], d['arrive'][1]


def walk(zones, start, cell):
    """{zone: the cells one comes to} from `cell` of zone `start`."""
    seen = collections.defaultdict(set)
    seen[start].add(tuple(cell))
    todo = [(start, cell[0], cell[1])]
    while todo:
        for name, x, z in steps(zones, *todo.pop()):
            if (x, z) not in seen[name]:
                seen[name].add((x, z))
                todo.append((name, x, z))
    return seen


def cause(zones, name, seen):
    """Why one does not come to `name`."""
    doors = [(n, d) for n, z in zones.items() for d in z['doors'] if d['to'] == name and n != name]
    joined = sorted(n for n, z in zones.items() if n != name and any(j['to'] == name for j in z['joins']))
    if not doors and not joined:
        return 'no door or join leads to it'
    come = [(n, d) for n, d in doors if seen.get(n)]
    if come:
        n, d = come[0]
        return 'one is in %s but does not come to its door %s' % (n, d['id'])
    near = [n for n in joined if seen.get(n)]
    if near:
        return 'one is in %s but finds no cell to cross over its join' % near[0]
    return 'its ways in start in zones not come to: %s' % ', '.join(sorted({n for n, _ in doors} | set(joined))[:4])


def report(zones, start, cell, expected=EXPECTED, shut=SHUT):
    """(expected lines, unexpected lines), one per zone not come to, or come to with no way out."""
    seen = walk(zones, start, cell)
    known, other = [], []
    for name in sorted(zones):
        if seen.get(name):
            if not any(d['to'] != name for d in zones[name]['doors']) and not zones[name]['joins']:
                why = next((text for pattern, text in shut if re.fullmatch(pattern, name)), None)
                (known if why else other).append('%s: %s' % (name, why or 'no way out of it'))
            continue
        why = next((text for pattern, text in expected if re.fullmatch(pattern, name)), None)
        if why:
            known.append('%s: %s' % (name, why))
        else:
            other.append('%s: %s' % (name, cause(zones, name, seen)))
    return known, other


def main(argv):
    if len(argv) != 1:
        print(__doc__)
        return 2
    with open(os.path.join(argv[0], 'index.json'), encoding='utf-8') as f:
        index = json.load(f)
    zones = {}
    for name in index['zones']:
        with open(os.path.join(argv[0], 'zones', name + '.json'), encoding='utf-8') as f:
            zones[name] = json.load(f)
    known, other = report(zones, index['start']['zone'], index['start']['cell'])
    for line in other:
        print('FAULT       ' + line)
    for line in known:
        print('expected    ' + line)
    seen = walk(zones, index['start']['zone'], index['start']['cell'])
    print('%d zones, %d come to, %d lines expected, %d NOT expected' % (len(zones), sum(1 for n in zones if seen.get(n)), len(known), len(other)))
    return 1 if other else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
