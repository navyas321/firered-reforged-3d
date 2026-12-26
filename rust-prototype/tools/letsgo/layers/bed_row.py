"""The bed one rests on in the made bedroom: its cells, written to the layer ("bed") for the game, which answers FireRed's cells only in
FireRed's own room."""
import json
import os

BEDROOM = 'bedroom'      # the game's `bed_cells` names this map alone


def lay(world):
    """Over every written layer of the world. -> [report line]."""
    folder, out = os.path.join(world, 'layers'), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith('.json'):
            continue
        path = os.path.join(folder, name)
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
        zone_path = os.path.join(world, 'zones', '%s.json' % layer.get('zone'))
        if layer.get('firered') != BEDROOM or not os.path.isfile(zone_path):
            continue
        with open(zone_path, encoding='utf-8') as f:
            zone = json.load(f)
        cells = sorted({tuple(c) for piece in zone.get('furniture', []) if 'bed' in piece['name'].split('/')[-1] for c in piece['cells']},
                       key=lambda c: (c[1], c[0]))
        if cells:
            layer['bed'] = [list(c) for c in cells]
            with open(path, 'w', encoding='utf-8', newline='\n') as f:
                json.dump(layer, f, separators=(',', ':'))
            out.append('%s: the bed on %d cells' % (name[:-5], len(cells)))
    return out
