"""rock_field ends whatever a zone holds: five_island's making spun for good (31 December). A building's bare cell (`lot_rock`) takes no
height from the building's own floor, and one with nothing else beside it was asked again every round."""
import threading

import made_ground


def within(seconds, do):
    """`do()`'s result, or None when it has not ended (the thread is left to die with the run)."""
    out = []
    at = threading.Thread(target=lambda: out.append(do()), daemon=True)
    at.start()
    at.join(seconds)
    return out[0] if out else None


def walled_in(wide=1):
    """A building's `wide` bare cells with nothing but the building's own floor round them, its two sides a metre apart."""
    row = '.' * (wide + 2)
    inside = '.' + '#' * wide + '.'
    return {
        'kind': 'route', 'cells': [row, inside, row], 'walls': [' ' * (wide + 2), ' ' + 'r' * wide + ' ', ' ' * (wide + 2)],
        'heights': [[0] * (wide + 2), [0] * (wide + 2), [100] * (wide + 2)],
        'lot_rock': [[x, 1] for x in range(1, wide + 1)],
        'gate_floors': [[x, z, 0, 'g'] for x in range(wide + 2) for z in range(3) if not (z == 1 and 0 < x <= wide)],
    }


def test_a_bare_cell_walled_in_by_its_building_s_floor_ends_as_the_lid_of_its_lowest_neighbour():
    for wide in (1, 3):
        laid = within(20, lambda: made_ground.rock_field(walled_in(wide)))
        assert laid is not None, 'the round never ends'
        _, faces = laid
        for x in range(1, wide + 1):
            assert faces[x, 1] == (round(made_ground.KERB, 4), 'lid'), faces


def test_a_bare_cell_beside_it_takes_that_rock_s_height_first():
    zone = walled_in(3)
    zone['cells'] = ['.....', '.####', '.....']
    zone['walls'] = ['     ', ' rrrr', '     ']
    zone['tops'] = ['     ', '    T', '     ']
    laid = within(20, lambda: made_ground.rock_field(zone))
    assert laid is not None, 'the round never ends'
    tops, faces = laid
    assert all(faces[x, 1] == (tops[4, 1], 'rock') for x in (1, 2, 3)), (tops, faces)
