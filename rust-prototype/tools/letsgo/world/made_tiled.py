"""One maker for one FireRed thing: what stands in a made room that FireRed names by its picture alone (no behaviour) is read from the tile's
number in the room's second tileset, as made_furniture.FROM reads a behaviour. So every floor, every layout and every rest house comes from
one reading, and no hand row names a cell. What a behaviour, the computer or the healer makes is made_furniture's and not repeated here.
The tiles come from the zone's layers file (`tiles`, `tiles_forms`: layers/added/make.py)."""

_COUNTER_STAND = (0x2EB, 0x390, 0x2ED, 0x2F3, 0x398, 0x2F5, 0x2FB, 0x382, 0x2FD)      # the stand with the button, a counter like the others
_FLOOR_LAMPS = tuple(range(0x392, 0x398)) + tuple(range(0x399, 0x3A0))      # the same stand with another floor's lamps lit
_FLOOR_POST = (0.18, 0.55)      # (radius, height) in cells: FireRed draws a short round post, one a cell

# tileset -> (tile numbers, what stands there). 'region': one thing over the touching cells; 'cell': one a cell; 'pair': one over the cell and
# the next east; 'mat': one flat rug under its mark; 'post': a round post made by rule in the cell; 'counter': the cell is counter.
SETS = {
    'trainer_tower': [
        ((0x2E1, 0x2E2, 0x2E4, 0x2E5), 'region', {'from': 't007r0801', 'part': 'stairs_01_02_001|stairs_01_02_003', 'turn': 270}),      # the lobby's stairs up
        ((0x2E6, 0x2E7), 'region', {'rule': 'rail', 'of': ['t002pc01', 'counter02_com_pc']}),
        ((0x303, 0x304, 0x306, 0x307), 'region', {'from': 't007r0801', 'part': 'stairs_01_02_001|stairs_01_02_003', 'turn': 90}),      # a floor's stairs up
        ((0x30D, 0x30E, 0x310, 0x311), 'region', {'from': 't001r0102', 'part': 'floor_stairs', 'turn': 90, 'sunk': True}),
        ((0x363, 0x364, 0x366, 0x367), 'region', {'from': 't001r0102', 'part': 'floor_stairs', 'turn': 90, 'sunk': True}),
        ((0x2C7,), 'cell', {'from': 't001r0101', 'part': 'bm_shelf05'}),      # the cabinet with the cross (its lower cell)
        ((0x2F0,), 'cell', {'from': 'r025r0101', 'part': 'pc01_', 'on': 'counter'}),      # the records console
        ((0x2A8, 0x2AA), 'pair', {'from': 't011r0501', 'part': 'statue01_02', 'on': 'counter'}),
        ((0x2DD,), 'cell', {'from': 'r025r0101', 'part': 'plant01'}),
        ((0x2C3, 0x356), 'cell', {'from': 't007r0501', 'part': 'elevator01_01', 'wall': True}),
        ((0x2D3,), 'mark', {'rule': 'ball_mark'}),      # the Poke Ball floor marks, three cells by two
        ((0x2C9,), 'mat', {'rule': 'rug'}),
        ((0x380, 0x388, 0x389, 0x38B), 'post', _FLOOR_POST),
        ((0x2B9,), 'cell', {'rule': 'partition', 'on': 'counter'}),      # the lobby's white partition, on an arm of its counter (BUG-5e1a7b85)
        ((0x369, 0x36A), 'post', (0.04, 1.2)),      # the roof's aerials
        ((0x321, 0x322, 0x325, 0x326, 0x328), 'face', {'rule': 'tower_face', 'on': 'face'}),      # the top row of the Tower's own wall
        (_COUNTER_STAND + _FLOOR_LAMPS + (0x2A8, 0x2A9, 0x2AA, 0x2AB, 0x2B9, 0x2C1, 0x2E8, 0x2F0), 'counter', None),      # 0x2E8: over the console; 0x2B9, 0x2C1: the arm under the lobby's partition
    ],
    'silph_co': [
        ((0x99, 0x395), 'cell', {'from': 't005r0101', 'part': 'box01_1'}),      # the Rocket Warehouse's crate stacks
        ((0x2A0,), 'cell', {'rule': 'floor_arrow', 'turn': 0}),      # the spin arrows, each tile its own way: up, left, down, right
        ((0x2A1,), 'cell', {'rule': 'floor_arrow', 'turn': 90}),
        ((0x2A8,), 'cell', {'rule': 'floor_arrow', 'turn': 180}),
        ((0x2A9,), 'cell', {'rule': 'floor_arrow', 'turn': 270}),
    ],
    'safari_zone_building': [
        ((0x296,), 'cell', {'from': 'r025r0101', 'part': 'plant01'}),
        ((0x291,), 'cell', {'from': 'r005r0101', 'part': 'chair05_01'}),      # FireRed's round stool
        ((0x2AF, 0x29F, 0x2BA, 0x2A6), 'cell', {'from': 't005r0101', 'part': 'box01_1'}),
        ((0x2AB,), 'mat', {'rule': 'rug'}),
        ((0x2BB, 0x29C, 0x2A4, 0x2B6, 0x2A5), 'counter', None),
    ],
}
# tileset -> (a tile, the tile under it, what stands on the upper one's cell): a pair FireRed draws one thing with
UNDER = {'lab': ((806, 814, {'rule': 'case_rock'}),)}      # the display case's rock, on its orange stand (BUG-5e1a7c2e)
CONSOLE_ARM = 0x2F0      # the console's counter runs under the cell west of it too


def _touching(cells):
    left, out = set(cells), []
    while left:
        group, todo = set(), [left.pop()]
        while todo:
            x, z = todo.pop()
            group.add((x, z))
            for near in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if near in left:
                    left.discard(near)
                    todo.append(near)
        out.append(group)
    return sorted(out, key=min)


def of_tiles(tiles, tileset):
    """{'rows': furnished()'s rows, 'counters': {cell}, 'posts': [(x, z, radius, height)]} of a layout whose tile numbers are `tiles`
    (rows of them); empty for a tileset with no table. A row with `on` stands on the counter and floors nothing."""
    out = {'rows': [], 'counters': set(), 'posts': []}
    for numbers, how, thing in SETS.get(tileset, ()):
        cells = [(x, z) for z, row in enumerate(tiles) for x, tile in enumerate(row) if tile in numbers]
        if how == 'counter':
            out['counters'] |= set(cells)
            out['counters'] |= {(x - 1, z) for x, z in cells if tiles[z][x] == CONSOLE_ARM}
        elif how == 'post':
            out['posts'] += [(x, z, *thing) for x, z in cells]
        elif how == 'face':      # one row for the whole wall face, in the row of cells north of its tiles (its face is their north edge)
            if cells:
                xs, zs = [x for x, _ in cells], [z for _, z in cells]
                out['rows'].append(dict(thing, cells=[min(xs), min(zs) - 1, max(xs) - min(xs) + 1, 1]))
        elif how == 'region':
            for group in _touching(cells):
                xs, zs = [x for x, _ in group], [z for _, z in group]
                out['rows'].append(dict(thing, cells=[min(xs), min(zs), max(xs) - min(xs) + 1, max(zs) - min(zs) + 1]))
        else:
            for x, z in cells:
                box = [x - 1, z, 3, 2] if how == 'mark' else [x - 1, z, 3, 1] if how == 'mat' else [x, z, 2 if how == 'pair' else 1, 0 if thing.get('wall') else 1]
                out['rows'].append(dict(thing, cells=box))
    for upper, lower, thing in UNDER.get(tileset, ()):
        out['rows'] += [dict(thing, cells=[x, z, 1, 1]) for z, (row, below) in enumerate(zip(tiles, tiles[1:])) for x, tile in enumerate(row)
                        if tile == upper and below[x] == lower]
    return out
