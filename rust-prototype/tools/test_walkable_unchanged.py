"""Nothing of FireRed's grid changes with the world's looks (design WORLD-reads-as-it-plays WR-1, section 4 test 5):
the set of walkable tiles of every map is the one recorded in tools/walkable-sets.json (a hash per map of each cell's
tile letter, collision bits and behaviour, made from the game data of 0.7.3: no game content).

usage: python tools/test_walkable_unchanged.py [--record]   (needs data/world.json; says so and passes without it)
"""
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, 'letsgo'))
import game_data  # noqa: E402
WORLD = game_data.data_file('world.json', os.path.dirname(HERE))
RECORD = os.path.join(HERE, 'walkable-sets.json')


def walkable_hashes(world):
    out = {}
    for m in world['maps']:
        w = len(m['tiles'][0])
        h = hashlib.sha256()
        # Berry Forest's flower clumps are lettered 'f' too since outdoor-never-drawn, and were '.'
        bed = '.' if m['id'] == 'berry_forest' else 'p'
        for z, row in enumerate(m['tiles']):
            for x, ch in enumerate(row):
                i = z * w + x
                # flower-beds: a bed's cell is lettered 'f' and was 'p'; both are walked floor, so the record holds it as it was
                h.update(f"{bed if ch == 'f' else ch}{(m['cells'][i] >> 10) & 3}{m['behaviors'][i]},".encode())
        out[m['id']] = h.hexdigest()[:16]
    return out


def main(argv):
    if not os.path.exists(WORLD):
        print('skipped: no data/world.json here (made from your own game by tools/import_world.py)')
        return 0
    have = walkable_hashes(json.load(open(WORLD, encoding='utf-8')))
    if '--record' in argv:
        json.dump(dict(_comment=__doc__.splitlines()[0], maps=have), open(RECORD, 'w', encoding='utf-8'), indent=1)
        print('recorded', len(have), 'maps')
        return 0
    want = json.load(open(RECORD, encoding='utf-8'))['maps']
    bad = [i for i in sorted(set(want) | set(have)) if want.get(i) != have.get(i)]
    for i in bad:
        print('FAIL', i, 'walkable tiles differ' if i in want and i in have else 'map added or gone')
    print('ok', len(have), 'maps' if not bad else '')
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
