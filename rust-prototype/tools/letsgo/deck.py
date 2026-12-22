"""Rule D, one plan per deck over water (piers, quays, jetties, plank bridges). Step D1: which cells are deck, and each deck as one run."""
import math

import wet_rules

# FireRed's deck metatiles by tileset (numbers as in world.json's cells), read by eye from its own tiles: a deck's floor and its rim (the deck's edge tile).
# The side a water cell shows under a deck (general 0x1cd..0x1cf) is water and no deck cell. A tileset's row counts on every map that wears it.
DECK_TILES = {
    'primary/general': frozenset((0x1BD, 0x1BE, 0x1BF, 0x1C5, 0x1C6, 0x1C7)),      # planks
    'secondary/vermilion_city': frozenset((0x1C1, 0x302, 0x303)) | frozenset(range(0x31B, 0x320)) | frozenset(range(0x2D4, 0x2DF)),      # dock, rims, gangway
    'secondary/lavender_town': frozenset((0x2F3, 0x2F4, 0x2F5, 0x2FC, 0x2FD, 0x304, 0x305)),
    'secondary/sevii_islands_123': frozenset((692, 693, 694)),
    'secondary/sevii_islands_45': frozenset((760, 761, 762)),
    'secondary/sevii_islands_67': frozenset((739, 740, 741)),
}
BEACH = (0x17, 0x21)      # MB_SHALLOW_WATER, MB_SAND: a sand bar with water on two sides is shore, never a pier


def cells(fm):
    """The deck cells of a map, by FireRed's tiles: a set of (x, z). A blocked rim is deck; a water cell never is."""
    ids = set().union(*(DECK_TILES.get(t, frozenset()) for t in fm.get('tilesets') or []))
    got = fm.get('cells') or []
    w = len(fm['tiles'][0])
    return {(i % w, i // w) for i, c in enumerate(got) if c & 0x3FF in ids and fm['tiles'][i // w][i % w] != 'W'}


def runs(got):
    """Touching deck cells are one deck: [set of cells], by each run's first cell."""
    left, out = set(got), []
    while left:
        run, todo = set(), [min(left)]
        left.discard(todo[0])
        while todo:
            x, z = todo.pop()
            run.add((x, z))
            for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if n in left:
                    left.discard(n)
                    todo.append(n)
        out.append(run)
    return out


def sea_cells(fm):
    """(cells sea and bed lie under, those of them the table does not name): every deck cell, and a walked cell with water on two opposite sides that is no
    beach (`wet_rules.pier_sea_cells`: a bridge whose tiles the table does not name yet keeps its sea rather than showing the void)."""
    named = cells(fm)
    behaviours = fm.get('behaviors') or []
    w = len(fm['tiles'][0])
    unnamed = [(x, z) for x, z in wet_rules.pier_sea_cells(fm['tiles']) if (x, z) not in named and not (behaviours and behaviours[z * w + x] in BEACH)]
    return sorted(named | set(unnamed)), unnamed


DECK_PAST_MODEL, DECK_LEVEL = 0.25, 0.05      # rule c: how far outside the outline, and off the walked height, a model's deck may lie


def source(run, tris, walk):
    """Rule c: 'model' when Let's Go's deck triangles `tris` cover every cell of the deck `run` (16 samples a cell), have no corner more than DECK_PAST_MODEL
    outside its cells and lie within DECK_LEVEL of the walked height `walk(x, z)` under them; else 'made': the deck is made whole and nothing is mixed."""
    for t in tris:
        for x, y, z in t:
            if not any(math.hypot(max(abs(x - a) - 0.5, 0.0), max(abs(z - b) - 0.5, 0.0)) <= DECK_PAST_MODEL + 1e-9 for a, b in run):
                return 'made'
    for a, b in run:
        for i in range(4):
            for k in range(4):
                px, pz = a - 0.5 + (i + 0.5) / 4, b - 0.5 + (k + 0.5) / 4
                if not any(y is not None and abs(y - walk(px, pz)) <= DECK_LEVEL for y in (_height_in(t, px, pz) for t in tris)):
                    return 'made'
    return 'model'


def _height_in(t, x, z):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-12:
        return None
    u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
    v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
    w = 1 - u - v
    return u * ay + v * by + w * cy if min(u, v, w) >= -1e-9 else None
