"""Two trainers' sights on a zone: a pair of standing trainers whose lines cross there, or one of whom stands in the other's line, where
FireRed's own map has neither. One walk into such a place starts two battles (S.S. Anne's B1F rooms, Viridian Gym).

    python sights.py <world folder>     the pairs of the made world (data/world.json, assets/letsgo/world), one a line
"""
import glob
import json
import sys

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
