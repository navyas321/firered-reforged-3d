"""Let's Go's own placed Pokemon stood in the made world (a `person` spot that names one, spots.py): each as itself, on a shut cell, saying
nothing, as a helper the maker draws. FireRed's wins: a cell any event or walk of a layer names, or a door or another spot holds, is left
as it is, as is a spot FireRed's event was laid on; so is a cell whose shutting would cut the zone's walked ground."""
import json
import os

RISES, HUNG, SHELL = 0.2, 1.8, 30      # a thing's middle stands between these, a hung one higher; a piece of so many cells is the room itself


def _named(value, out):
    """Every [x, z] anywhere in a layer's file."""
    if isinstance(value, list) and len(value) == 2 and all(type(v) is int for v in value):
        out.add(tuple(value))
    else:
        for v in (value.values() if isinstance(value, dict) else value if isinstance(value, list) else ()):
            _named(v, out)


def _pieces(open_):
    """How many joined pieces the cells `open_` are."""
    left, n = set(open_), 0
    while left:
        n += 1
        todo = [left.pop()]
        while todo:
            x, z = todo.pop()
            for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if c in left:
                    left.remove(c)
                    todo.append(c)
    return n


def things(zone):
    """The cells a thing of the room rises on (zone `furniture`): a table, a chair, a shelf. The floor and the carpets lie flat (their middle
    hardly over the floor), a window or a picture hangs over the cell, and the room's whole shell covers many cells and is no one thing."""
    return {tuple(c) for f in zone.get('furniture', ()) if RISES < f['at'][1] < HUNG and len(f['cells']) < SHELL
            and not any(w in f['name'].rsplit('/', 1)[-1].lower() for w in ('floor', 'carpet')) for c in f['cells']}


def zone_stood(zone, layers):
    """The zone file with its Pokemon stood, `layers` its layers' files; None where none is."""
    if not any('pokemon' in s for s in zone.get('spots', [])):
        return None
    taken, used = set(), set()
    for layer in layers:
        _named({k: v for k, v in layer.items() if k != 'spots'}, taken)
        used.update((layer.get('spots') or {}).values())
    for d in zone.get('doors', []):
        _named([d.get('cells'), d.get('arrive')], taken)
    for s in zone['spots']:
        if 'pokemon' not in s:
            _named([s['cell'], s.get('cells')], taken)
    taken |= things(zone)      # a creature of Let's Go's does not stand inside a thing (BUG-5e1a7c09): it is not laid
    faced = set()      # what A is pressed on: a shelf, a sign, a thing
    for layer in layers:
        faced.update(tuple(a['cell']) for a in layer.get('acts', []))
        faced.update(tuple(c) for k, c in (layer.get('cells') or {}).items() if not k.startswith(('warp:', 'trigger:')))
    rows = [list(r) for r in zone['cells']]
    open_ = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '.'}
    spots, changed = [], False
    for s in zone['spots']:
        cell = tuple(s['cell'])
        if 'pokemon' not in s or s['id'] in used or cell in taken or rows[cell[1]][cell[0]] not in '.# ':
            spots.append(s)
            continue
        x, z = cell
        if any(abs(a - x) + abs(b - z) == 1 and not open_ & {(a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)} - {cell} for a, b in faced):
            spots.append(s)      # the one cell it is faced from
            continue
        if cell in open_:
            beside = open_ - {cell}
            if _pieces(beside) > _pieces(open_):
                spots.append(s)
                continue
            open_ = beside
        x, z = cell
        rows[z][x] = '#'
        taken.add(cell)
        y = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        spots.append({'id': s['id'].replace(':person:', ':helper:'), 'kind': 'helper', 'cell': list(cell), 'at': [x + 0.5, y, z + 0.5],
                      'turn': s.get('turn', 0), 'scale': [1, 1, 1], 'model': s['pokemon']})
        changed = True
    return dict(zone, spots=spots, cells=[''.join(r) for r in rows]) if changed else None


def stand(world, say=print):
    """Writes every zone file of `world` whose Pokemon can be stood."""
    top, laid = os.path.join(world, 'zones'), os.path.join(world, 'layers')
    if not os.path.isdir(top):
        return
    layers = {}
    for f in sorted(os.listdir(laid)) if os.path.isdir(laid) else []:
        if f.endswith('.json'):
            with open(os.path.join(laid, f), encoding='utf-8') as fh:
                layer = json.load(fh)
            layers.setdefault(layer.get('zone'), []).append(layer)
    count = 0
    for f in sorted(os.listdir(top)):
        if not f.endswith('.json'):
            continue
        path = os.path.join(top, f)
        with open(path, encoding='utf-8') as fh:
            zone = json.load(fh)
        new = zone_stood(zone, layers.get(f[:-len('.json')], []))
        if new:
            count += sum(s['kind'] == 'helper' for s in new['spots']) - sum(s['kind'] == 'helper' for s in zone['spots'])
            with open(path, 'w', encoding='utf-8', newline='\n') as fh:
                json.dump(new, fh, separators=(',', ':'))
    say("world: %d of Let's Go's own Pokemon stood" % count)
