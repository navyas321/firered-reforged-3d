"""furn-made-by-rule (owner pick 12-21 16:29): a piece made by rule takes FireRed's own colour, the mean colour of the metatile picture on its cell.

The colours are read from tile-colours.json alone (tools/make_tile_colours.py makes it where the decomp is; a player's PC has no decomp). A metatile the
table lacks leaves the maker its own default colour, with one line in the log, and never stops a room."""
import json
import os

TABLE = 'tile-colours.json'
_tables = {}
_told = set()


def _table(proto):
    if proto not in _tables:
        try:
            with open(os.path.join(proto, TABLE), encoding='utf-8') as f:
                _tables[proto] = json.load(f)
        except (OSError, ValueError) as error:
            print(f'rooms: {TABLE} cannot be read ({type(error).__name__}): the made pieces take their own default colours', flush=True)
            _tables[proto] = {}
    return _tables[proto]


def cave_rgb(proto, map_id):
    """{'floor': (r, g, b), 'wall': (r, g, b), 'ice': ... where it has ice} in 0..255: the underground map's own FireRed colours (make_tile_colours.add_caves); {} when the table
    holds none."""
    return {k: tuple(round(v * 255) for v in c) for k, c in _table(proto).get('cave:' + map_id, {}).items()}


def patch_rgb(proto, map_id):
    """{'patch': (r, g, b), 'plain': (r, g, b)} in 0..1: the colours of a made cave's floor patch and of the floor round it (make_tile_colours.add_patch); {} where the
    map has none."""
    return _table(proto).get('patch:' + map_id, {})


def metatile_rgb(proto, tilesets, mid):
    """(r, g, b) in 0..1 of metatile `mid` of a map whose tilesets are `tilesets` [primary, secondary] (as world.json holds them), or None where the picture is
    all clear or the table does not hold it."""
    row = _table(proto).get('|'.join(tilesets), {})
    if str(mid) not in row:
        key = (proto, tuple(tilesets), mid)
        if _table(proto) and key not in _told:
            _told.add(key)
            print(f'rooms: no FireRed colour for metatile {mid} of {"|".join(tilesets)}: the maker\'s own default', flush=True)
        return None
    got = row[str(mid)]
    return tuple(got) if got else None


def cell_rgb(proto, fr, cell):
    w = len(fr['tiles'][0])
    return metatile_rgb(proto, fr['tilesets'], fr['cells'][cell[1] * w + cell[0]] & 0x3FF)


def skirting(rows):
    """FireRed's skirting on a wall's face picture (`rows`: 16 rows of 16 (r, g, b), 0..255): the band of another colour at the wall's foot, over the
    floor's shadow. [r, g, b, pixel rows] (0..1), or None: no band, a wall of stripes up and down, or a pattern."""
    far = lambda a, b: sum(abs(x - y) for x, y in zip(a, b)) > 40
    shade = lambda c: max(c) - min(c) < 40 and sum(c) / 3 < 140
    mode = lambda row: max(set(row), key=lambda c: (row.count(c), c))
    even = [sum(not far(c, mode(row)) for c in row) >= 14 for row in rows]
    end = 16
    while end and even[end - 1] and shade(mode(rows[end - 1])):
        end -= 1
    body = mode(rows[0]) if even[0] else None
    if body is None:
        return None
    top = next((y for y in range(end) if not even[y] or far(mode(rows[y]), body)), end)      # the body ends; a line of its colour in the band is the band's
    high = end - top
    if not 2 <= high <= 10 or top < 4 or not all(even[top:end]):
        return None
    band = [mode(rows[y]) for y in range(top, end) if far(mode(rows[y]), body)]
    return [round(sum(c[i] for c in band) / len(band) / 255.0, 4) for i in range(3)] + [high]


def foot_of(proto, tilesets, mid):
    """The skirting FireRed draws on metatile `mid` of tilesets `tilesets`, as the table holds it: [r, g, b, pixel rows] or None."""
    return _table(proto).get('foot', {}).get('|'.join(tilesets), {}).get(str(mid))
