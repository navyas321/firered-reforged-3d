"""Maps batch 4: which donor draws a map that has no Let's Go model of its own (stand_ins.json), and the census of such maps.

usage: python stand_in.py [world.json]      prints one line per map and the counts by donor.
The drawing itself (FireRed's ground, its buildings, standing things, cliffs, water and ladders in the donor's materials, design 3.1
points 1 to 6) is `make` below, still to be written against the importer's pieces; this module is the choice that decides what it is
given, and the test that every such map has a donor."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TABLE = os.path.join(HERE, 'stand_ins.json')
ROOTS = os.path.join(HERE, 'letsgo_roots.json')
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))


def table():
    return json.load(open(TABLE, encoding='utf-8'))


def secondary(fm):
    t = fm.get('tilesets') or []
    return t[1] if len(t) > 1 else (t[0] if t else '')


def wants_stand_in(fm, have):
    """A map is drawn by a stand-in when it has no row in letsgo_roots.json and is not a room: an outdoor map or cave, and the
    island harbours (indoor maps on the outdoor tilesets). Every other indoor map is the rooms' (batch 3)."""
    if fm['id'] in have:
        return False
    if fm.get('indoor'):
        return secondary(fm) == 'secondary/island_harbor'
    return True


def donor(fm, rules=None):
    """The rule of stand_ins.json for a map, by its secondary tileset and map type, or None."""
    rules = rules or table()['rules']
    sec, typ = secondary(fm), fm.get('map_type')
    for r in rules:
        if r['tileset'] == sec and ('*' in r['types'] or typ in r['types']):
            return r
    return None


def census(maps, have=None):
    """[(map id, rule or None)] for every map that wants a stand-in."""
    have = have if have is not None else {r['map'] for r in json.load(open(ROOTS, encoding='utf-8'))['models']}
    rules = table()['rules']
    return [(m['id'], donor(m, rules)) for m in maps if wants_stand_in(m, have)]


def main(argv):
    path = argv[1] if len(argv) > 1 else os.environ.get('FIRERED_WORLD_JSON') or os.path.join(ROOT, 'data', 'world.json')
    maps = json.load(open(path, encoding='utf-8'))['maps']
    rows = census(maps)
    counts = {}
    for mid, r in rows:
        key = r['donors'][0] if r else 'NO DONOR'
        counts[key] = counts.get(key, 0) + 1
        print(mid, '->', key)
    print(len(rows), 'maps;', counts)
    return 1 if any(r is None for _, r in rows) else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
