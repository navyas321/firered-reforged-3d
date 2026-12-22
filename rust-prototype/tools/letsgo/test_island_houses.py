"""sevii-own-houses (BUG-36d757b9): an island's house takes the Let's Go one-storey town house whose roof is nearest in colour to FireRed's roof of that
house, then nearest in width. Made-up houses and a made-up block; no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import tile_colour  # noqa: E402

PURPLE = ('town_a', 'doorway', 0.0, 0.0, (130, 98, 159), 5)
RED = ('town_b', 'doorway', 0.0, 0.0, (189, 73, 73), 5)


def test_a_purple_roof_takes_the_purple_house():
    assert imp.island_house_order((150 / 255, 100 / 255, 170 / 255), 5, (RED, PURPLE)) == [PURPLE, RED]
    wide = PURPLE[:5] + (7,)
    assert imp.island_house_order((130 / 255, 98 / 255, 159 / 255), 5, (wide, PURPLE)) == [PURPLE, wide], 'the same colour: the nearer width'


def test_the_roof_is_the_block_without_its_wall_row():
    fm = dict(tiles=['...'] * 3, cells=[700, 700, 700, 700, 700, 700, 701, 701, 701], tilesets=['a', 'b'])
    block = {(x, z) for x in range(3) for z in range(3)}
    real, seen = tile_colour.metatile_rgb, []
    try:
        tile_colour.metatile_rgb = lambda proto, sets, mid: seen.append(mid) or {700: (0.5, 0.2, 0.6), 701: (0.0, 1.0, 0.0)}[mid]
        assert imp.roof_colour(fm, block) == (0.5, 0.2, 0.6) and 701 not in seen
    finally:
        tile_colour.metatile_rgb = real


def test_every_rule_made_island_has_its_colours_and_the_houses_are_asked_for():
    import json
    proto = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    table = json.load(open(os.path.join(proto, 'tile-colours.json'), encoding='utf-8'))
    assert len(table['primary/general|secondary/sevii_islands_45']) > 100
    src = open(imp.__file__, encoding='utf-8').read()
    assert 'island_house_cands(models, e, fm, maps' in src


def test_a_house_with_no_door_of_its_own_is_first_a_copy_of_its_own_towns_house():
    """BUG-b232e688: a town's doors that other ways in own are left out of the stand-ins, so the next town's house was lent (Celadon (11, 14): Cerulean's)."""
    door = lambda kind, x: dict(kind=kind, centre=(x, 5.0), node='door%d' % x)
    near, far, shop = door('house', 4), door('house', 30), door('shop', 6)
    rec = dict(name='town_x', doors=[far, shop, near])
    got = imp.own_town_houses([dict(rec=rec)], dict(at=(5, 5), kind='house'))
    assert [d for _, d in got] == [near, far]
    assert imp.own_town_houses([dict(rec=rec)], dict(at=(5, 5), kind='shop')) == [], 'a Mart, Center or Gym keeps its own kind rule'
    src = open(imp.__file__, encoding='utf-8').read()
    assert 'own_town_houses(md_list, e)' in src


def test_an_own_house_that_fits_at_no_scale_is_sized_to_its_block(monkeypatch):
    """BUG-b232e688: where no copy of the own town's house stands (the placement's bounds), it is fitted to FireRed's block before another town's is lent."""
    town = [('rec', 'up'), ('rec', 'down')]
    seen = []
    monkeypatch.setattr(imp, 'doorless_copy', lambda models, c, e, fm, ground: seen.append((c[1], e['doorless'])) or (dict(door=c[1]) if c[1] == 'down' else None))
    assert imp.own_town_fit(None, town, dict(at=(5, 5)), (3, 7, 2, 4), None, None) == dict(door='down')
    assert seen == [('up', (3, 7, 2, 4)), ('down', (3, 7, 2, 4))]
    assert imp.own_town_fit(None, town, dict(at=(5, 5)), None, None, None) is None, 'no share of a block'
    assert 'own_town_fit(models, town, e, share' in open(imp.__file__, encoding='utf-8').read()
