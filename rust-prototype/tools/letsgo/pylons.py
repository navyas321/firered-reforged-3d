"""route10-pylons-missing (batch 6 beside FireRed, L6): FireRed draws two red steel pylons at the Power Plant's west side; Let's Go has no such thing, so
they are made by rule in their cells and colours: a lattice mast on a grey foot, one on each blocked cell that holds a pylon's base (R15: nothing of
FireRed's is left out)."""

# the metatiles of secondary/lavender_town that draw a pylon's foot on a blocked cell (Route 10's two, west of the Power Plant)
BASES = frozenset((0x2ed, 0x351))
TILESET = 'secondary/lavender_town'
HIGH = 2.2      # tiles: the drawing stands two cells high
HALF = 0.34     # tiles: a leg's distance from the mast's middle; inside its own cell
RED, FOOT = (200 / 255.0, 60 / 255.0, 50 / 255.0, 1.0), (172 / 255.0, 189 / 255.0, 205 / 255.0, 1.0)


def cells(fm):
    """The cells a pylon stands on."""
    if TILESET not in (fm.get('tilesets') or ()):
        return []
    w = len(fm['tiles'][0])
    return [(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if c == 'X' and fm['cells'][z * w + x] & 0x3ff in BASES]


def solids(x, z, y):
    """(steel, foot): the boxes of one mast on cell (x, z), its ground at height `y`."""
    def box(u0, v0, w0, u1, v1, w1):
        return ((x + u0, y + v0, z + w0), (x + u1, y + v1, z + w1))
    t = 0.05
    steel = [box(u - t, 0.0, w - t, u + t, HIGH, w + t) for u in (-HALF, HALF) for w in (-HALF, HALF)]
    for k, level in enumerate((0.55, 1.15, 1.75, HIGH - 0.06)):
        for w in (-HALF, HALF):
            steel.append(box(-HALF, level, w - 0.03, HALF, level + 0.06, w + 0.03))
            steel.append(box(w - 0.03, level, -HALF, w + 0.03, level + 0.06, HALF))
        # the brace between two levels, as a stair of short bars (the drawing's V and X)
        for s in range(5 if k < 3 else 0):
            u = -HALF + (s + 0.5) * HALF * 2 / 5 if k % 2 == 0 else HALF - (s + 0.5) * HALF * 2 / 5
            steel.append(box(u - 0.08, level + 0.06 + s * 0.11, HALF - 0.03, u + 0.08, level + 0.11 + s * 0.11, HALF + 0.03))
    steel.append(box(-0.48, HIGH - 0.06, -0.05, 0.48, HIGH + 0.04, 0.05))      # the arm the wires hang from
    foot = [box(-0.42, -0.3, -0.42, 0.42, 0.14, 0.42)]
    return steel, foot


# the general tileset's short wooden posts (the Safari Zone, the way to Viridian Forest's gate house), which Let's Go has no part for either: they stood
# as rock mounds (BUG-023393bd)
POSTS = frozenset((0xdb, 0xdc, 0xdd))
WOOD, WOOD_TOP = (128 / 255.0, 88 / 255.0, 52 / 255.0, 1.0), (196 / 255.0, 154 / 255.0, 100 / 255.0, 1.0)


def post_cells(fm):
    """The cells a wooden post stands on."""
    if 'primary/general' not in (fm.get('tilesets') or ()):
        return []
    w = len(fm['tiles'][0])
    return [(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if c == 'X' and fm['cells'][z * w + x] & 0x3ff in POSTS]


def post_solids(x, z, y):
    """(wood, top): the boxes of one post in the middle of cell (x, z), its ground at height `y`."""
    def box(half, y0, y1):
        return ((x - half, y + y0, z - half), (x + half, y + y1, z + half))
    return [box(0.17, -0.2, 0.55)], [box(0.13, 0.55, 0.62)]


def write(out, fm, ground):
    """One glb at `out` with every pylon and wooden post of `fm` at its tile coordinates; the cells they stand on (none: no file is written)."""
    import import_letsgo_rooms as rooms
    parts = {}
    for at, of, names in ((cells(fm), solids, (('hall_steel', RED), ('hall_base', FOOT))),
                          (post_cells(fm), post_solids, (('hall_post', WOOD), ('hall_post_top', WOOD_TOP)))):
        for x, z in at:
            for key, boxes in zip(names, of(x, z, ground(x, z))):
                parts.setdefault(key, []).extend(boxes)
    at = sorted(cells(fm) + post_cells(fm), key=lambda c: (c[1], c[0]))
    if at:
        rooms._made_parts(out, [(n, rgba, boxes) for (n, rgba), boxes in parts.items()], tops_out=True)
    return at
