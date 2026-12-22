"""BUG-445face1: the Cycling Road's ledge at Route 17's south end wore the grass lip the game draws on every ledge: a raised green kerb across the asphalt.
A ledge with FireRed's paving, sand or earth on both its sides is listed, and the game draws no grass lip on it."""
import import_letsgo_field as field


def test_a_ledge_between_paved_cells_is_listed_and_one_at_a_lawn_is_not():
    fm = dict(tiles=['...', 'LLL', '...'], behaviors=[0, 0, 0, 0x3B, 0x3B, 0x3B, 0, 0, 0])
    weight = lambda x, z: {0: 1.0, 1: 0.0 if z == 0 else 1.0, 2: 1.0 if z == 0 else 0.0}[x]
    assert field.ledge_paved(fm, weight) == [[0, 1]]
    fm = dict(tiles=['.L.'], behaviors=[0, 0x38, 0])
    assert field.ledge_paved(fm, lambda x, z: 1.0) == [[1, 0]], 'a ledge jumped eastward: the cells west and east of it'


def test_route_17s_south_ledge_is_listed():
    import json
    import os
    import game_data
    import ground_pictures
    proto = field.PROTO
    with open(game_data.data_file('world.json', proto), encoding='utf-8') as f:
        world = json.load(f)['maps']
    fm = next(m for m in (world.values() if isinstance(world, dict) else world) if m['id'] == 'route17')
    got = field.ledge_paved(fm, lambda x, z: ground_pictures.ground_weight(proto, fm, x, z), lambda x, z: ground_pictures.grey_road(proto, fm, x, z))
    assert all([x, 158] in got for x in (8, 9, 10)), got[-12:]
    assert [13, 158] not in got, 'lawn above it: the grass lip stays'
    src = open(field.__file__, encoding='utf-8').read()
    assert "heights['ledge_paved'] = ledge_paved(fm" in src
