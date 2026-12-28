"""BUG-5e1a7bdf, Seafoam: the floor under the tall grass is Let's Go's second ground, whose soil is the floor's two pictures the
other way round, so every quad of it stood on the floor with a straight edge."""
import make_zone


def made(*grounds):
    """A made file's materials: each ground's six picture slots by name (grass pair, soil pair, blend, mask)."""
    names = sorted({n for g in grounds for n in g[1]})
    return dict(images=[dict(uri=n) for n in names], textures=[dict(source=i) for i in range(len(names))],
                materials=[dict(name=name, extras=dict(lg=dict(mix=6, tex=[names.index(n) for n in pictures]))) for name, pictures in grounds])


def laid(j, name):
    m = next(m for m in j['materials'] if m['name'] == name)
    return [j['images'][j['textures'][i]['source']]['uri'] for i in m['extras']['lg']['tex']]


def test_a_soil_pair_that_is_the_floor_s_pair_turned_round_is_laid_in_the_floor_s_order():
    floor = ['grd001', 'grd002', 'grd003', 'grd004', 'blend', 'rock']
    grass = ['grass01', 'grass02', 'grd002', 'grd001', 'blend', 'glass']
    j = made(('floor', floor), ('grass', grass))
    make_zone.one_soil_order(j)
    assert laid(j, 'grass') == ['grass01', 'grass02', 'grd001', 'grd002', 'blend', 'glass']
    assert laid(j, 'floor') == floor


def test_a_soil_pair_of_its_own_and_one_in_the_floor_s_order_are_left():
    floor = ['lawn1', 'lawn2', 'soil1', 'soil2', 'blend', 'mask']
    own = ['lawn1', 'lawn2', 'soil2', 'soil1', 'blend', 'mask']     # no ground shows soil1 and soil2 as its grass
    same = ['grass01', 'grass02', 'lawn1', 'lawn2', 'blend', 'mask']
    j = made(('floor', floor), ('own', own), ('same', same))
    make_zone.one_soil_order(j)
    assert (laid(j, 'floor'), laid(j, 'own'), laid(j, 'same')) == (floor, own, same)
