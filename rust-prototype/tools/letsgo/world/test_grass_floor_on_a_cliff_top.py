"""BUG-5e1a7bdf, Seafoam B3F: the floor under the tall grass lies on a cliff's top, the only other ground there, and its soil pair
is that top's two pictures the other way round."""
import make_zone


def made(*grounds):
    """A made file's materials: each (name, mix, its six picture slots by name)."""
    names = sorted({n for g in grounds for n in g[2]})
    return dict(images=[dict(uri=n) for n in names], textures=[dict(source=i) for i in range(len(names))],
                materials=[dict(name=name, extras=dict(lg=dict(mix=mix, tex=[names.index(n) for n in pictures]))) for name, mix, pictures in grounds])


def soil(j, name):
    m = next(m for m in j['materials'] if m['name'] == name)
    return [j['images'][j['textures'][i]['source']]['uri'] for i in m['extras']['lg']['tex']][2:4]


CLIFF = ['grd001', 'grd002', 'rock', 'rock', 'blend', 'rock']


def test_the_floor_under_tall_grass_on_a_cliff_s_top_takes_the_top_s_order():
    j = made(('cliff001_01', 1, CLIFF), ('shadowtable02_t', 6, ['grass01', 'grass02', 'grd002', 'grd001', 'blend', 'glass']))
    make_zone.one_soil_order(j)
    assert soil(j, 'shadowtable02_t') == ['grd001', 'grd002']


def test_a_ground_that_is_no_floor_under_grass_is_not_read_against_a_cliff():
    j = made(('cliff001_01', 1, CLIFF), ('greenblend01_com', 6, ['lawn1', 'lawn2', 'grd002', 'grd001', 'blend', 'mask']))
    make_zone.one_soil_order(j)
    assert soil(j, 'greenblend01_com') == ['grd002', 'grd001']
