"""kindle-road-steps (BUG-26a22704): Kindle Road's way up to Mt. Ember is FireRed's rock steps, walked into from below; a cave mouth's building stood there as a gate
with a black opening. A warp whose arrow walks one straight onto rock stairs is a way up by steps: no building, the steps are drawn on their own cells."""
import world_fit


def fm(stairs):
    w = 5
    behaviours = [0] * 25
    behaviours[2 * w + 2] = 0x64      # a north arrow warp on (2, 2)
    behaviours[1 * w + 2] = 0x2a if stairs else 0
    return dict(id='a', tiles=['XXXXX'] * 2 + ['X...X'] * 3, behaviors=behaviours, connections=[{}], tilesets=[], warps=[dict(at=[2, 2], map='up')])


MAPS = dict(up=dict(indoor=False, map_type='MAP_TYPE_ROUTE', connections=[], tilesets=[]))


def test_a_way_up_by_steps_takes_no_building():
    assert world_fit.entries(fm(True), MAPS) == []


def test_a_way_between_two_maps_under_the_sky_is_open_ground_and_one_into_a_cave_keeps_its_mouth():
    """WAY-KIND (forest-way-in, BUG-1664c46c): FireRed draws a gap between trees or rocks there, not a building."""
    cave = dict(up=dict(indoor=False, map_type='MAP_TYPE_UNDERGROUND', connections=[], tilesets=[]))
    assert world_fit.entries(fm(False), MAPS) == []
    assert [e['kind'] for e in world_fit.entries(fm(False), cave)] == ['cave']
