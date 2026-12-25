"""The walls FireRed means a player not to see (BUG-5e1a7b73: KOGA's maze, 68 mint blocks in ours).

FireRed marks them in their picture and nowhere else: their behaviour is the floor's and only their map bits shut them, and the piece is the
floor beside it but for a pale dot in each corner (8 pixels of 256). PIECES names those pieces by their tileset. A place shut by them has its
layer say so, and the maker then stands no block where a player would look for none (world/unseen.py). Let's Go draws nothing there either."""
import json
import os

PIECES = {'secondary/fuchsia_gym': (0x282, 0x28a)}      # the maze's wall, and its end against the room's side


def walls(place):
    """The cells (x, y) of a world.json map that such a piece shuts."""
    pieces = {p for tileset in place.get('tilesets', ()) for p in PIECES.get(tileset, ())}
    if not pieces:
        return []
    width = len(place['tiles'][0])
    return [(i % width, i // width) for i, word in enumerate(place['cells'])
            if word & 0x3ff in pieces and place['tiles'][i // width][i % width] == 'X']


def lay(world, maps):
    """Over every written layer of the world. -> [report line]."""
    folder, out = os.path.join(world, 'layers'), []
    for name in sorted(os.listdir(folder)):
        if not name.endswith('.json'):
            continue
        path = os.path.join(folder, name)
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
        found = sum(len(walls(maps.get(here, {}))) for here in [layer.get('firered')] + [a.get('firered') for a in layer.get('also', [])])
        if found:
            layer['unseen_walls'] = True
            with open(path, 'w', encoding='utf-8', newline='\n') as f:
                json.dump(layer, f, separators=(',', ':'))
            out.append('%s: FireRed draws none of its %d walls' % (name[:-5], found))
    return out
