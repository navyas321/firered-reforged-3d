"""The walls' grass check (import_letsgo_field.grass_beside) asks a map's ground class of every cell beside a rock, on Kanto maps too: the map run
stopped at Route 24 and Route 25 because FireRed's yellow ground table held the Sevii tilesets alone."""
import json
import os
import struct
import textwrap

import pytest
from PIL import Image

import game_data
import import_letsgo_field as field
import stand_in

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def world():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        w = json.load(f)['maps']
    return {m['id']: m for m in (w.values() if isinstance(w, dict) else w)}


def test_every_outdoor_map_answers_whether_each_cell_is_grass():
    maps = world()
    stopped = {}
    for mid, fm in maps.items():
        if 'primary/general' not in (fm.get('tilesets') or []):
            continue
        h, w = len(fm['tiles']), len(fm['tiles'][0])
        grass = field.grass_beside(fm, maps)
        try:
            for z in range(-1, h + 1):
                for x in range(-1, w + 1):
                    grass(x, z)
        except Exception as e:      # every map is tried, so the list is whole
            stopped[mid] = str(e)[:120]
    assert not stopped, (len(stopped), stopped)


def test_a_wall_on_a_kanto_map_of_cerulean_s_tileset_is_made_to_the_end():
    w = 4
    fm = dict(id='made_up_kanto', tiles=['XXXX', '....', '....'], behaviors=[0] * 12, cells=[1] * 12, tilesets=['primary/general', 'secondary/cerulean_city'])
    grass = field.grass_beside(fm)
    assert [grass(x, 1) for x in range(w)] == [True] * w


def test_every_outdoor_tileset_s_yellow_ground_is_firered_s_own():
    """The Kanto rows of the table worked out again from the decomp, by the census of test_stand_in's Sevii rows; skipped without the decomp."""
    dec = os.path.join(PROTO, 'reference', 'pokefirered', 'data', 'tilesets')
    if not os.path.isdir(dec):
        pytest.skip('no decomp at reference/pokefirered')
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'test_stand_in.py'), encoding='utf-8') as f:
        src = f.read()
    at = src.index('    def folder(name):', src.index('def test_the_yellow_ground_table'))
    census = textwrap.dedent(src[at:src.index('    maps, isles = _island_maps()', at)])
    ns = dict(os=os, struct=struct, Image=Image, stand_in=stand_in, dec=os.path.join(PROTO, 'reference', 'pokefirered'))
    exec(census, ns)
    for s in sorted({m['tilesets'][1] for m in world().values() if (m.get('tilesets') or [None])[0] == 'primary/general'}):
        pixels, (_, n) = ns['ground_pixels']('primary/general', s)
        got = {640 + i for i in range(n) if sum(p == stand_in.YELLOW for p in pixels(640 + i)) * 2 >= len(pixels(640 + i)) > 0}
        assert stand_in.YELLOW_GROUND[s] == got, s
