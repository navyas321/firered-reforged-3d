"""landmark-own-kind (BUG-b1b82934, Two Island's Game Corner): Celadon's Game Corner is ten cells wide, and no size of its own stands on the five cells that
are its share of Two Island's block, so a house was drawn there. A landmark that does not stand takes its own building, sized to its share of the block."""
import import_letsgo_field as imp


def test_the_share_of_a_block_is_the_full_rows_nearer_this_way_in():
    block = {(x, z) for x in range(32, 42) for z in (7, 8, 9)} | {(x, 6) for x in (39, 40, 41)} | {(40, 10)}
    here, other = dict(cells=[(39, 9)], at=(39, 9)), dict(cells=[(33, 9)], at=(33, 9))
    assert imp.landmark_share(block, here, [here, other]) == (37, 41, 7, 9)
    assert imp.landmark_share(block, here, [here]) == (32, 41, 7, 9)


def test_the_landmarks_own_building_is_sized_to_the_share(monkeypatch):
    walls = lambda x0, x1, z0, z1: [('wall', ((x0, 0.0, z0), (x1, 1.0, z0), (x1, 1.0, z1))), ('wall', ((x0, 0.0, z0), (x0, 1.0, z1), (x1, 1.0, z1)))]
    corner = (dict(name='town007_00'), dict(node='doorway', centre=(33.5, 21.1), opening='down', bbox=(33.0, 34.0, 20.9, 21.1)))
    house = (dict(name='town002_00'), dict(node='town002_00_doorway', centre=(5.0, 5.0), opening='down'))
    monkeypatch.setattr(imp, 'building_parts', lambda models, rec, d: [dict(key=1, tris=walls(30.2, 40.2, 17.8, 22.2))])
    monkeypatch.setattr(imp, 'building_of', lambda models, rec, d: {1})
    monkeypatch.setattr(imp.world_fit, 'door_face', lambda d: (33.5, 21.1))
    seen = {}

    def placed(parts, src, dst, scale, ground, fm, cells, **kw):
        seen.update(kw)
        return [], 0.0
    monkeypatch.setattr(imp.area_rules, 'placed_cells', placed)
    e = dict(cells=[(39, 9)], at=(39, 9), map='two_island_game_corner', kind='house')
    got = imp.landmark_copy(None, [house, corner], e, {}, None, (37, 41, 7, 9))
    assert got['rec'] is corner[0]
    # nothing is squeezed under 0.7: the ten cell wide front at 0.7 is two cells too wide, which come out of its middle
    assert got['axis'] == (0.7, 0.7) and abs(got['slice'][0] - 2.0) < 0.01 and abs(got['slice'][1] - 0.08) < 0.01
