"""R15: FireRed's furniture that answers, where the zone's model names no piece of its kind (the layers' `acts`): the named part of a Let's Go room
that is one (fixer3-runs' acts_kinds named them from the files) stands on the cell. A sign is Pallet's signboard; a telephone,
which no part is named, is made by rule."""
import os
import sys

from . import furniture

sys.path.append(os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'layers'))
import acts  # noqa: E402  (the layers' own rule of which piece is of a kind)

# FireRed's behaviour -> (the Let's Go zone, a word of its part's name). The piece is of FireRed's kind and stands at its own size: none over 1.25 cells
# wide (a wider one was shrunk to a quarter, the owner's sunk PC). Let's Go holds no map or whiteboard so narrow: those two await the pick.
FROM = {0x81: ('t001r0101', 'bm_shelf05'), 0x82: ('t008r0201', 'showcase_01'), 0x83: 'pc',       # the computer the layers' `pc` stands, by make_zone.computer(): three parts of one room
        0x85: ('r003pc01', 'com_pc_map_01'),
        0x93: ('t001r0301', 'whiteboard'), 0x94: ('t001r0201', 'bm_picture01'), 0x95: ('r005r0101', 'machine05_01'), 0x97: ('t003r0101', 'display_screen'),
        0x98: ('t007r0401', 'poster02'), 0x99: ('r012r0101', 'teaset01_01'), 0x9A: ('r002g0101', 'dustbox01'), 0x9B: ('r002r0101', 'cup01_01'),
        0x9E: ('r005r0101', 'machine05_01'), 0x9F: ('r025r0101', 'toolbox_bottom'), 0x90: ('r012r0101', 'cutting_board'),
        # the kinds FireRed only reads out, where the place's own model has none: its set, shelf, screen, board or machine
        0x86: ('t009gym01', 'tv01'), 0xA1: ('t009gym01', 'tv01'), 0x89: ('t001r0101', 'bm_shelf05'), 0x8B: ('t001r0201', 'shelf05_1'),
        0xA2: ('t001r0201', 'shelf05_1'), 0x8A: ('r012r0101', 'kitchenset'), 0x8C: ('r012r0101', 'teaset01_01'), 0x8D: ('t003r0101', 'display_screen'),
        0xA3: ('t003r0101', 'display_screen'), 0x8E: ('t001r0301', 'whiteboard'), 0x8F: ('t007r0401', 'poster02'), 0xA0: ('r005r0101', 'machine05_01'),
        # signs (Center, Mart, Indigo Plateau's two): the notice board of Mt. Moon's mouth
        **{behavior: ('r004d0101', 'signboard_keiziban') for behavior in (0x87, 0x88, 0x91, 0x92)}}
# FireRed draws a bookcase two cells wide: two bookshelf cells side by side take one of Let's Go's with books in it (1.82 wide, Lorelei's),
# at its own size. One lone bookshelf cell takes FROM's wooden cabinet. (`shelf06` of t008r0101, which FROM named for these kinds, is a steel
# locker: material bm_shelf15_01, a door with vent slits. FireRed draws none.)
PAIRS = {0x81: ('t007r0701', 'bm_shelf01')}
# FireRed's region map and boards are laid at their own size, on the middle of the cells they span, never shrunk to one (D-1786): what is
# wider than its cell hangs over the wall beside it, and moves along the wall where another hung thing is there.
OWN_SIZE = frozenset((0x85, 0x8E, 0x93))
MADE_BY_RULE = {0x96: 'wall_phone',      # no Let's Go part is named a telephone
                0x20: 'floor_switch', 0x66: 'floor_hole'}      # Victory Road's switches and a boulder's holes: walked floor, no furniture
IN_THE_FLOOR = (0x20, 0x66)      # these lie in their own cell, facing no way
SIDES = (((0, 1), 0), ((1, 0), 90), ((-1, 0), 270), ((0, -1), 180))      # the open side looked for, and the turn that faces it


SIGNS = (0x87, 0x88, 0x91, 0x92)


def unstood(asked, planted):
    """The signs, as (cell, behavior), whose board is not stood: the cell lies in a planter and the same sign has a clear cell beside it,
    where its board stands. The cell still reads out."""
    signs = {(tuple(a['cell']), a['behavior']) for a in asked if a['behavior'] in SIGNS}
    return {((x, z), b) for (x, z), b in signs if (x, z) in planted
            and any(((x + dx, z + dz), b) in signs and (x + dx, z + dz) not in planted for (dx, dz), _ in SIDES)}


def lacking(asked, zone):
    """Of the layers' answers `asked` (dict(cell, behavior)), those with no piece of their kind in the zone on their cell, one a cell."""
    out = {}
    for a in asked:
        cell = tuple(a['cell'])
        if a['behavior'] == 0x80:      # a counter the layers say: Let's Go's own, nothing to make
            continue
        theirs = acts.of_kind(a['behavior'], zone.get('spots', []), zone.get('furniture', ()))
        if a['behavior'] == acts.PHONE:      # only the room's telephone beside this one answers for it
            theirs = acts.near_own(theirs, cell)
        if not theirs:      # a room with its own is not given a second (marts' tools, shelves, computers)
            out.setdefault(cell, a['behavior'])
    # a sign two cells wide is one board, on the cell that is not before a doorway; a sign before a doorway has none (it still reads out)
    before = {(x, z - 1) for d in zone.get('doors', []) for x, z in d.get('cells', ())}
    for (x, z), b in sorted(out.items()):
        if b in SIGNS and out.get((x, z)) == b and out.get((x + 1, z)) == b:
            del out[(x, z) if (x, z) in before else (x + 1, z)]
    out = {c: b for c, b in out.items() if not (b in SIGNS and c in before)}
    # FireRed's hung thing two cells wide is one thing
    return sorted(((c, b) for c, b in out.items() if not (b in acts.HUNG and out.get((c[0] - 1, c[1])) == b)), key=lambda i: (i[0][1], i[0][0]))


def source(behavior, cell, zone, furnished, hung=False):
    """FROM's word for what stands on `cell`. FireRed's computer is a screen on a wall only where the cell is one: with floor behind its shut
    cells it stands on a desk in the room, so it is the computer and its desk, or nothing more where the room's own furniture (`furnished`,
    its cells) stands there."""
    if behavior != acts.COMPUTER or hung:      # `hung`: the layer found no cell for its desk, and put the screen on a wall
        return FROM.get(behavior)
    (x, z), rows = cell, zone.get('cells', [])
    while z and rows[z - 1][x] == '#':
        z -= 1
    if z and rows[z - 1][x] == '.':
        return None if tuple(cell) in furnished else FROM[0x83]
    return FROM[behavior]


def lift(behavior, cell, zone, low):
    """How far a made piece is moved from the height it has in its own room (its foot `low` above that floor): a small thing with nothing
    that holds it under its cell stands on the floor."""
    return -low if behavior in acts.SMALL and tuple(cell) not in acts.holders(zone.get('furniture', ())) else 0


def open_side(cells, x, z):
    """((dx, dz), turn) of the first open cell beside (x, z); to the south where none is."""
    for (dx, dz), turn in SIDES:
        if 0 <= z + dz < len(cells) and 0 <= x + dx < len(cells[z + dz]) and cells[z + dz][x + dx] == '.':
            return (dx, dz), turn
    return SIDES[0]


def face(behavior, cell, zone):
    """((dx, dz), turn) of a made piece: what hangs over furniture that stands against the wall hangs on the wall behind it, facing south; anything else
    faces its open side."""
    x, z = cell
    rows = zone.get('cells', [])
    under = any([x, z] in f['cells'] for f in zone.get('furniture', ()))
    if behavior in acts.HUNG and under and (z == 0 or rows[z - 1][x] != '.'):
        return (0, -1), 0
    return open_side(rows, x, z)


def face(behavior, cell, zone):
    """((dx, dz), turn, z) of a made piece on `cell`: what would hang over furniture hangs on the wall behind it instead, facing south (below the wall's
    own row); anything else stands on its cell, facing its open side."""
    x, z = cell
    rows = zone.get('cells', [])
    if behavior in acts.HUNG and any([x, z] in f['cells'] for f in zone.get('furniture', ())):
        top = z
        while top and rows[top - 1][x] == '#':
            top -= 1
        if top < z and (not top or rows[top - 1][x] != '.'):      # a block with floor behind it is no wall to move back to
            return (0, -1), 0, top + 1
    return (*open_side(rows, x, z), z)


COUNTER_COLOUR = 7      # a point's own colour, where Let's Go paints the shadow of what stands on its counter


def counter_as_placed(model, gltf, run=False):
    """A counter part as we stand it, bare: the grey Let's Go paints into its top's points (the shadow of a till that is not
    there) is white. `run`: one length of a counter that goes on, so its rounded end is squared. `gltf`: the reader (its `FS`,
    the number formats). The model itself is left as it is."""
    import struct
    meshes = list(model['meshes'])
    for i in sorted({g['mesh'] for g in model['groups']}):
        mesh = meshes[i]
        offsets, stride = {}, 0
        for a in mesh['attrs']:
            code, size = gltf.FS[a['fmt']]
            offsets.setdefault(a['type'], (stride, '<' + code * a['count']))
            stride += size * a['count']
        data = bytearray(mesh['data'])
        starts = range(0, len(data) - len(data) % stride, stride)
        where, how = offsets[0]
        points = [struct.unpack_from(how, data, s + where) for s in starts]
        top, side = (max(p[k] for p in points) for k in (1, 0))
        near = (top - min(p[1] for p in points)) * 0.02
        if run:
            # the straight side ends where the rounding begins: the farthest point that is still at the full width
            end = max(p[2] for p in points if p[0] >= side - near)
            for s, p in zip(starts, points):
                if p[2] > end:
                    struct.pack_into(how, data, s + where, p[0], p[1], end, *p[3:])
        if COUNTER_COLOUR in offsets:
            at, kind = offsets[COUNTER_COLOUR]
            for s, p in zip(starts, points):
                r, g, b, *rest = struct.unpack_from(kind, data, s + at)
                full = 1.0 if kind[1] in 'ef' else 255
                if p[1] >= top - near and r == g == b < full:
                    struct.pack_into(kind, data, s + at, *([int(full) if kind[1] in 'Bh' else full] * 3), *rest)
        meshes[i] = dict(mesh, data=bytes(data))
    return dict(model, meshes=meshes)


def part_of(model, word):
    """The model's groups whose part is named so (the hashes left out), `a|b` either name; `word` a list: those whose own bone's name begins
    with one of it (a part Let's Go gives no name but a hash)."""
    if isinstance(word, str):
        return dict(model, groups=[g for g in model['groups'] if any(w in furniture.name_of(model['bones'], g['bone']) for w in word.split('|'))])
    return dict(model, groups=[g for g in model['groups'] if model['bones'][g['bone']]['name'].startswith(tuple(word))])
