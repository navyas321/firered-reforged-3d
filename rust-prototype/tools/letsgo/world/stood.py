"""Let's Go's own placed Pokemon stood in the made world (a `person` spot that names one, spots.py): each as itself, on a shut cell, saying
nothing, as a helper the maker draws. FireRed's wins: a cell any event or walk of a layer names, or a door or another spot holds, is left
as it is, as is a spot FireRed's event was laid on, and in a room every one of a kind FireRed has there; so is a cell whose shutting would cut the zone's walked ground."""
import json
import os

RISES, HUNG, SHELL = 0.2, 1.8, 30      # a thing's middle stands between these, a hung one higher; a piece of so many cells is the room itself
NORTH = frozenset((0x86, 0x87, 0x88, 0x8D, 0x8E))      # layers/acts.py FACING_NORTH: answer only one who faces north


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
    # a creature of Let's Go's does not stand inside a thing (BUG-5e1a7c09): a thing's cells and those Let's Go's own collision holds in their
    # middle (read.py middle_shut: a tall shelf, the corner behind a sofa): it stands beside them
    held = things(zone) | {tuple(c) for c in zone.get('middle_shut', ())}
    # in a room FireRed's own creature of a kind is the one of its kind: no copy of Let's Go's beside it (anchors.creatures_world)
    theirs = {'pm%04d_00' % n for layer in layers for n in layer.get('creatures', ())} if zone.get('kind') == 'room' else set()
    faced, fixed = [], set()      # (what A is pressed on, the cells it is pressed from); where somebody stands or the layer shuts a cell
    for layer in layers:
        events = {k: tuple(c) for k, c in (layer.get('cells') or {}).items() if not k.startswith(('warp:', 'trigger:'))}
        fixed.update(c for k, c in events.items() if k.startswith('npc:'))
        fixed.update(tuple(b['cell']) for b in layer.get('blocked', []))
        acted = [(tuple(a['cell']), a.get('behavior')) for a in layer.get('acts', [])] + [(c, None) for c in events.values()]
        for (x, z), behavior in acted:
            faced.append(((x, z), {(x, z + 1)} if behavior in NORTH else {(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)}))
    rows = [list(r) for r in zone['cells']]
    open_ = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '.'}
    spots, changed = list(zone['spots']), False

    def may(cell):      # nobody and nothing of FireRed's there, the last cell a thing is faced from kept, the walked ground not cut
        x, z = cell
        if cell in taken or cell in held or rows[z][x] not in '.# ':
            return False
        stand = open_ - fixed      # nobody presses A or walks through from a cell somebody or a thing is on
        if any(cell in sides and not sides & stand - {cell} for _, sides in faced):
            return False
        return cell not in stand or _pieces(stand - {cell}) <= _pieces(stand)

    ours = [(n, s) for n, s in enumerate(spots) if 'pokemon' in s and s['pokemon'] not in theirs and s['id'] not in used and tuple(s['cell']) not in taken]
    # those on their own cell first, so that one stood beside a thing takes no other's
    for n, s in sorted(ours, key=lambda o: tuple(o[1]['cell']) in held):
        cell = tuple(s['cell'])
        if cell in held:      # inside a thing: the nearest free walked cell of the room
            free = sorted((c for c in open_ if may(c)), key=lambda c: (abs(c[0] - cell[0]) + abs(c[1] - cell[1]), c[1], c[0]))
            if not free:
                continue
            cell = free[0]
        elif not may(cell):
            continue
        x, z = cell
        open_ = open_ - {cell}
        rows[z][x] = '#'
        taken.add(cell)
        y = zone['heights'][z][x] / 100 if 'heights' in zone else 0.0
        spots[n] = {'id': s['id'].replace(':person:', ':helper:'), 'kind': 'helper', 'cell': list(cell), 'at': [x + 0.5, y, z + 0.5],
                    'turn': s.get('turn', 0), 'scale': [1, 1, 1], 'model': s['pokemon']}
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
