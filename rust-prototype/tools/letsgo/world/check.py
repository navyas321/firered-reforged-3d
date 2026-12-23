"""The check of a made world: every door's two ends exist, every zone can be entered and left, and every zone is reached from the start
by doors and joins.

    python -m world.check <world folder>      (from tools/letsgo)"""
import json
import os
import sys


def _walked(zone, x, z):
    return 0 <= z < zone['height'] and 0 <= x < zone['width'] and zone['cells'][z][x] == '.'


def _passed(zone, x, z):
    """Walked, or water, which is surfed."""
    return 0 <= z < zone['height'] and 0 <= x < zone['width'] and zone['cells'][z][x] in '.~'


def _crosses(a, b, offset):
    """Whether a walked or surfed cell of `a` has such a cell of `b` beside it, or on its own place where `a` itself is blank."""
    dx, dz = offset
    for z in range(a['height']):
        for x in range(a['width']):
            if not _passed(a, x, z):
                continue
            for nx, nz in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                off = not (0 <= nx < a['width'] and 0 <= nz < a['height']) or a['cells'][nz][nx] == ' '
                if off and _passed(b, nx - dx, nz - dz):
                    return True
    return False


def faults(zones, start):
    """What is wrong, one line each. `zones` {name: the zone's file}."""
    out, ways = [], {name: set() for name in zones}
    for name in sorted(zones):
        zone = zones[name]
        for d in zone['doors']:
            if d['to'] not in zones:
                out.append('%s: leads to %s, which is not a zone' % (d['id'], d['to']))
                continue
            sound = True
            for x, z in d['cells']:
                if not _walked(zone, x, z):
                    out.append('%s: its cell %s is not walked in %s' % (d['id'], [x, z], name))
                    sound = False
            if not _walked(zones[d['to']], *d['arrive']):
                out.append('%s: it arrives on %s, not walked in %s' % (d['id'], d['arrive'], d['to']))
                sound = False
            if sound:
                ways[name].add(d['to'])
        for j in zone['joins']:
            if j['to'] in zones and _crosses(zone, zones[j['to']], j['offset']):
                ways[name].add(j['to'])
    entered = {to for name, tos in ways.items() for to in tos if to != name}
    shut = []
    for name in sorted(zones):
        if name not in entered:
            shut.append('%s: no way in' % name)
        if not ways[name] - {name}:
            shut.append('%s: no way out' % name)
    come, todo = {start}, [start]
    while todo:
        for to in ways[todo.pop()]:
            if to not in come:
                come.add(to)
                todo.append(to)
    named = {line.split(':')[0] for line in shut}
    far = sorted(set(zones) - come - named)
    return out + shut + (['not reached from %s: %s' % (start, ', '.join(far))] if far else [])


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
    found = faults(zones, index['start']['zone'])
    for line in found:
        print(line)
    print('%d zones, %d doors, %d faults' % (len(zones), sum(len(z['doors']) for z in zones.values()), len(found)))
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
