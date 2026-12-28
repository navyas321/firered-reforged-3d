"""Made-up places for the tests of a wall joint (BUG-5e1a7bc1, Cape Brink: two thin pale lines where walls with different feet meet). No rule
reads them yet: the design of the joints is not written. Rock stands at 3.31 with a rise of 1 (`TOPS`); the sand's floor lies at 1.81 and the
water's and the lower floor at 1.10, as at Cape Brink."""
TOPS = {'r': 1.0}


def _zone(cells, walls, heights):
    return {'kind': 'route', 'width': len(cells[0]), 'height': len(cells), 'cells': cells, 'walls': walls, 'heights': heights,
            'floor': [''.join(' ' if c in '#~' else 's' for c in row) for row in cells], 'floor_kinds': {'s': 'sand'}}


# Rock to the north and west: the west wall's foot steps from 1.81 to 1.10 just under the inside corner.
INSIDE_CORNER = _zone(['####', '#...', '#...', '#...'], ['rrrr', 'r   ', 'r   ', 'r   '],
                      [[331] * 4, [331, 181, 181, 181], [331, 110, 181, 181], [331, 110, 110, 110]])

# A block of rock in the middle: the floor north and west of it lies at 1.81, south and east at 1.10, so two walls turn round the block's
# north-east and south-west corners on different feet.
OUTSIDE_CORNER = _zone(['....', '.##.', '.##.', '....'], ['    ', ' rr ', ' rr ', '    '],
                       [[181] * 4, [181, 331, 331, 110], [181, 331, 331, 110], [110, 110, 110, 110]])

# One wall along the north: sand at 1.81 west, water at 1.10 east, so the wall's foot drops where the water meets it.
WALL_MEETS_WATER = _zone(['####', '..~~', '..~~'], ['rrrr', '    ', '    '],
                         [[331] * 4, [181, 181, 110, 110], [181, 181, 110, 110]])

ALL = {'inside corner': INSIDE_CORNER, 'outside corner': OUTSIDE_CORNER, 'wall meeting water': WALL_MEETS_WATER}
