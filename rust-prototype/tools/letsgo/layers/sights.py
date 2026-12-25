"""Two trainers' sights on a zone: a pair of standing trainers whose lines cross there, or one of whom stands in the other's line, where
FireRed's own map has neither. One walk into such a place starts two battles (S.S. Anne's B1F rooms, Viridian Gym).

    python sights.py <world folder>     the pairs of the made world (data/world.json, assets/letsgo/world), one a line
"""
import glob
import json
import sys

import anchors
from checks import FACES, SIDE_OF, _run


def meet(walked, a, b):
    """a, b: (cell, facing, sight); one who turns or walks has no facing and so no line of his own, only the cell he stands on.
    How two trainers' sights meet: 'stands in the line', 'lines cross', or None."""
    lines = [_run(walked, cell, side, sight) if side else [] for cell, side, sight in (a, b)]
    if b[0] in lines[0] or a[0] in lines[1]:
        return 'stands in the line'
    return 'lines cross' if set(lines[0]) & set(lines[1]) else None


def pairs(place, cells, sides, walked):
    """[(npc, npc, how)] of the FireRed map `place` on a zone: `cells` the made cell of each event, `sides` the made facing of those
    turned from FireRed's, `walked` the zone's walked cells."""
    width = len(place['tiles'][0])
    free = {(x, y) for y in range(len(place['tiles'])) for x in range(width) if not (place['cells'][y * width + x] >> 10) & 3}
    made, theirs = {}, {}
    for n in place.get('npcs', []):
        ident, own, sight = 'npc:%d' % n['local_id'], FACES.get(n.get('movement')), int(n.get('trainer_sight') or 0)
        if sight > 0 and ident in cells:
            made[ident] = (tuple(cells[ident]), own and sides.get(ident, own), sight)
            theirs[ident] = (tuple(n['at']), own, sight)
    names = sorted(made)
    return [(a, b, how) for i, a in enumerate(names) for b in names[i + 1:]
            for how in [meet(walked, made[a], made[b])] if how and not meet(free, theirs[a], theirs[b])]


def apart(place, cells, walked, grid, entrance, turned, facing, held=(), lines=(), under=()):
    """Stands apart the trainers of a failing pair: the second goes to the nearest free cell of his part of the room from which the two
    do not meet (the first, where the second has none), at FireRed's offset from the other where the floor has it. Where he still cannot
    from there looking as the zone turned him, he looks as FireRed has him. `facing`: the way each one's spot turns him. Moves `cells`,
    `turned` ({event: side}); -> the ids moved (their spot's facing no longer holds)."""
    way_of = {name: side for side, name in SIDE_OF.items()}
    npcs = {'npc:%d' % n['local_id']: n for n in place.get('npcs', []) if int(n.get('trainer_sight') or 0) > 0}
    moved = []

    def own(ident):
        return FACES.get(npcs[ident].get('movement'))

    def now(ident):
        return own(ident) and way_of.get(turned.get(ident)) or own(ident) and (None if ident in moved else facing.get(ident)) or own(ident)

    def failing():
        return pairs(place, cells, {i: now(i) for i in npcs if i in cells and now(i)}, walked)

    land = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == '.' and (x, y) in walked}
    water = {(x, y) for y, row in enumerate(grid) for x, c in enumerate(row) if c == '~' and (x, y) in walked}
    stepped = {tuple(c) for t in lines for c in t['cells']}
    for _ in range(len(npcs)):
        bad = failing()
        if not bad:
            break
        for mover, other in [(m, o) for a, b, _how in bad for m, o in ((b, a), (a, b))]:
            here = tuple(cells[mover])
            ground = water if here in water else land
            taken = {tuple(c) for i, c in cells.items() if i != mover and not i.startswith('trigger:')} | {tuple(entrance)}
            shut = {tuple(c) for c in held}
            floor = ground - shut - taken - set(under)      # nobody is stood into furniture
            near = anchors.distances(ground, here)
            start = tuple(entrance) if ground is land else here
            reached = set(anchors.distances(ground - shut - taken, start)) if ground is land else set(near)
            offset = tuple(npcs[mover]['at'][k] - npcs[other]['at'][k] + cells[other][k] for k in (0, 1))
            best = None
            for c in floor - stepped:
                if c not in reached or near.get(c, anchors.FAR) > anchors.SIGHT_WAY or (ground is land and c != here and len(set(anchors.distances(ground - shut - taken - {c}, start))) < len(reached) - 1):
                    continue
                for turn, way in enumerate(dict.fromkeys((now(mover), own(mover)))):
                    if way and not _run(walked, c, way, 1):
                        continue
                    trial = dict(cells, **{mover: c})
                    sides = {i: now(i) for i in npcs if i in cells and now(i)}
                    if way:
                        sides[mover] = way
                    if any(mover in (a, b) for a, b, _ in pairs(place, trial, sides, walked)):
                        continue
                    key = (c != offset, turn, near[c], c[1], c[0])
                    if best is None or key < best[0]:
                        best = (key, c, way)
            if best:
                _key, c, way = best
                cells[mover] = c
                moved.append(mover)
                if way and way != own(mover):
                    turned[mover] = SIDE_OF[way]
                else:
                    turned.pop(mover, None)
                break
        else:
            break
    return moved


def of_world(folder):
    """(the pairs judged, [(map, zone, npc, npc, how, made cells)]) of the made world in `folder`."""
    with open(folder + '/data/world.json', encoding='utf-8') as f:
        places = {m['id']: m for m in json.load(f)['maps']}
    at = folder + '/assets/letsgo/world'
    way = {name: side for side, name in SIDE_OF.items()}
    judged, failed = 0, []
    for path in sorted(glob.glob(at + '/layers/*.json')):
        with open(path, encoding='utf-8') as f:
            first = json.load(f)
        for layer in [first] + first.get('also', []):
            place = places.get(layer.get('firered'))
            if not place:
                continue
            with open('%s/zones/%s.json' % (at, layer['zone']), encoding='utf-8') as f:
                zone = json.load(f)
            walked = {(x, y) for y, row in enumerate(zone['cells']) for x, c in enumerate(row) if c in '.~'}
            walked |= {tuple(c) for c in layer.get('open', [])}
            walked -= {tuple(c) for c in layer.get('stands', [])} | {tuple(b['cell']) for b in layer.get('blocked', [])}
            facing = {s['id']: s.get('facing') for s in zone.get('spots', [])}
            sides = {e: way[facing[s]] for e, s in layer.get('spots', {}).items() if e.startswith('npc:') and facing.get(s) in way}
            sides.update({e: way[s] for e, s in layer.get('faces', {}).items() if s in way})
            count = sum(1 for n in place.get('npcs', []) if int(n.get('trainer_sight') or 0) > 0 and 'npc:%d' % n['local_id'] in layer['cells'])
            judged += count * (count - 1) // 2
            failed += [(layer['firered'], layer['zone'], a, b, how, (tuple(layer['cells'][a]), tuple(layer['cells'][b])))
                       for a, b, how in pairs(place, layer['cells'], sides, walked)]
    return judged, failed


if __name__ == '__main__':
    judged, failed = of_world(sys.argv[1])
    for place, zone, a, b, how, cells in failed:
        print('%s (%s): %s %s and %s %s: %s' % (place, zone, a, cells[0], b, cells[1], how))
    print('%d of %d pairs fail' % (len(failed), judged))
