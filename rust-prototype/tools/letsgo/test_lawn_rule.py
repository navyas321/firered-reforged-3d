"""lawn-drawn-bare (BUG-2b7c0cd6), paved-walk-as-lawn and route21-island-as-lawn: which picture the ground takes on a cell one walks on is FireRed's, whatever
Let's Go's ground has there. Made-up map; then FireRed's own colours at the places seen."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import game_data            # noqa: E402
import gf2glb               # noqa: E402
import ground_pictures      # noqa: E402
import tile_colour          # noqa: E402

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LAWN, SAND, PAVED = (0.45, 0.80, 0.64), (0.93, 0.89, 0.54), (0.85, 0.89, 0.89)


def test_firereds_colour_says_which_ground_a_walked_cell_takes(monkeypatch):
    fm = dict(id='made_up', tiles=['.p.XW'], cells=[1, 2, 3, 1, 1], tilesets=['primary/a', 'secondary/b'])
    monkeypatch.setattr(tile_colour, 'metatile_rgb', lambda proto, sets, mid: {1: LAWN, 2: SAND, 3: PAVED}[mid])
    assert [ground_pictures.ground_weight('', fm, x, 0) for x in range(6)] == [0.0, 1.0, 1.0, None, None, None], 'lawn, earth, paving; no rock, water or outside'


def test_the_soil_on_the_models_ground_and_under_the_games_follows_it():
    say = lambda x, z: 0.0 if x < 1 else 1.0 if x > 1 else None
    assert gf2glb.soil_said([0.8, 0.5, 0.1], [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (2.0, 0.0, 0.0)], say) == [0.0, 0.5, 1.0]
    weight = lambda x, z: [0.0, 1.0, None][x]
    assert ground_pictures.said_rows(['55.', '..7'], [[True, True, False], [True, False, True]], 1, weight) == ['09.', '0.7']


def test_the_places_seen_wrong_are_told_apart_by_the_table():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    maps = {m['id']: m for m in (world.values() if isinstance(world, dict) else world)}
    for mid, x, z, want in (('cerulean', 38, 12, 0.0), ('cerulean', 39, 25, 0.0), ('route24', 15, 18, 0.0), ('celadon', 34, 6, 1.0), ('route21_south', 8, 8, 1.0),
                            ('route21_south', 10, 9, 1.0)):
        assert ground_pictures.ground_weight(PROTO, maps[mid], x, z) == want, (mid, x, z)


def test_over_every_outdoor_map_lawn_takes_grass_and_paving_sand_and_earth_take_soil():
    """One rule, no list of places: every walked cell of every outdoor map is told, and its word is its own metatile's colour."""
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    told, maps_seen = {0.0: 0, 1.0: 0}, 0
    for fm in (world.values() if isinstance(world, dict) else world):
        if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
            continue
        maps_seen += 1
        w = len(fm['tiles'][0])
        for z, row in enumerate(fm['tiles']):
            for x, ch in enumerate(row):
                said = ground_pictures.ground_weight(PROTO, fm, x, z)
                if ch in 'XW':
                    assert said is None, (fm['id'], x, z)
                    continue
                rgb = tile_colour.metatile_rgb(PROTO, fm['tilesets'], fm['cells'][z * w + x] & 0x3FF)
                assert rgb is None and said is None or said == (0.0 if rgb[1] > rgb[0] * 1.3 else 1.0), (fm['id'], x, z, rgb, said)
                if said is not None:
                    told[said] += 1
    assert maps_seen > 60 and told[0.0] > 5000 and told[1.0] > 5000, (maps_seen, told)


def test_the_importer_gives_convert_and_the_drawn_holes_firereds_word():
    import import_letsgo_field as field
    fm = dict(id='made_up', tiles=['.p'], cells=[1, 2], tilesets=['primary/a', 'secondary/b'])
    assert field.ground_say(fm, 'made_up', True, 1.0, 0.0, 0.0) is None, 'a cave keeps its own ground'
    seen = []
    field.ground_pictures.ground_weight, real = (lambda proto, m, x, z: seen.append((x, z))), field.ground_pictures.ground_weight
    try:
        field.ground_say(fm, 'made_up', False, 2.0, 1.0, 3.0)(0.2, -1.3)
    finally:
        field.ground_pictures.ground_weight = real
    assert seen == [(1, 0)], seen
    src = open(field.__file__, encoding='utf-8').read()
    assert "say=ground_say(fm, mid, md['cave'], s, tx, tz)" in src and 'soil_rows = ground_pictures.said_rows(soil_rows' in src
