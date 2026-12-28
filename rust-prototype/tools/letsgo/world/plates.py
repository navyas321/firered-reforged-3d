"""Let's Go's own STRENGTH switches: the steel plates of a zone's model (materials `switch01_*`). `write`, run after the read step, puts their cells into
the zone file (`plates`), so the layers and the maker read one thing, on a new install as on an updated one; the plan's switch is laid on the
plate where one lies within a cell (boulders.onto_plates), and no square of ours is made on it."""
import json
import os
import sys

PLATE = 'switch'


def cells(triangles):
    """[[x, z]] of the zone's cells the plates' triangles lie in. `triangles`: (material name, three corners in the zone's cells)."""
    out = {(int(sum(p[0] for p in three) / 3 // 1), int(sum(p[2] for p in three) / 3 // 1)) for name, three in triangles if name.startswith(PLATE)}
    return [list(c) for c in sorted(out, key=lambda c: (c[1], c[0]))]


def of_zone(romfs, where, origin):
    """`cells` of a zone read from the game's files: its model's triangles (every pack of a long zone), no picture read."""
    from . import searocks
    from .meshes import let_go, triangles
    here = os.path.dirname(os.path.abspath(__file__))      # the maker imports its neighbours by their own names
    if here not in sys.path:
        sys.path.append(here)
    found = set()
    for model, names in searocks.models(romfs, where):
        if any(n.startswith(PLATE) for n in names):
            found |= {tuple(c) for c in cells((names[m], corners) for m, corners, _ in triangles(model, origin))}
            let_go(model)
    return [list(c) for c in sorted(found, key=lambda c: (c[1], c[0]))]


def write(romfs, world):
    """Every zone file of `world` that has a plate gets `plates`: a pass of its own after the reading (the reading itself loads no model
    parser for a place without water), ahead of the layers."""
    folder = os.path.join(world, 'zones')
    for name in sorted(os.listdir(folder)):
        if not name.endswith('.json'):
            continue
        path = os.path.join(folder, name)
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        if 'source' not in zone:      # a place of our own, in an update's world: Let's Go has no model of it
            continue
        found = of_zone(romfs, zone['source'], zone['origin'])
        if found == zone.get('plates', []):
            continue
        zone.pop('plates', None)
        if found:
            zone['plates'] = found
        with open(path + '.part', 'w', encoding='utf-8', newline='\n') as f:
            json.dump(zone, f, separators=(',', ':'))
        os.replace(path + '.part', path)


def unmade(asked, found):
    """`asked` (make_things') without the switches that lie on a plate of the model."""
    return [(what, a) for what, a in asked if not (what == 'act' and a['behavior'] == 0x20 and tuple(a['cell']) in found)]
