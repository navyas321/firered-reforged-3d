"""All piers by one rule: the rest of its part 3. Wood and stone pictures and the boards' direction, a platform's border board, the model's loose things
off a made deck (3f), sea and bed on every way out of the wet rules (3e), a made deck as ground and never a hole (3i). Made-up maps."""
import json
import os

import deck
import harbour_rules
import late_bare
import stand_in
import wet_rules
import world_fit
from test_wet_rules import water_scene

WATER, LAWN, PLANK, PLANK_ALONG_Z, PANEL_TILE, STONE = 0x12B, 0x008, 0x2F5, 0x349, 0x2F8, 0x2E1


def made_map(tiles, cells, secondary):
    return dict(id='t', tiles=tiles, cells=cells, behaviors=[0] * len(cells), tilesets=['primary/general', secondary], map_type='MAP_TYPE_CITY')


def picture(tmp_path, name):
    from PIL import Image
    path = str(tmp_path / (name + '.png'))
    Image.new('RGB', (8, 8), (90, 90, 90)).save(path)
    return path


def slab(x0, x1, z0, z1, y):
    return [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]


def test_each_cell_wears_its_kind_of_board(tmp_path):
    fm = made_map(['WWWW', 'W..W', 'WWWW'], [WATER] * 5 + [PLANK, PLANK_ALONG_Z] + [WATER] * 5, 'secondary/lavender_town')
    assert deck.wearing(fm, deck.PLANK_Z) == {(2, 1)} and not deck.wearing(fm, deck.PANEL)
    boards = deck.panel_boards({(1, 1), (2, 1)}, {(2, 1)}, lambda x, z: 0.5, lambda x, z: z != 0)
    assert len(boards) == 2 and all(abs(v[1] - 0.505) < 1e-9 for q in boards for v in q), 'the south and the east edge'


def test_a_loose_thing_on_a_made_deck_goes_whole_and_a_fence_stays(tmp_path):
    faces = {'bm_container': [slab(0.6, 1.4, 0.6, 1.4, 0.5), slab(4.0, 5.0, 0.6, 1.4, 0.5)], 'fence01': [slab(0.6, 1.4, 0.6, 1.4, 0.9)]}
    pic = {k: picture(tmp_path, k) for k in faces}
    path = stand_in.write_faces(str(tmp_path / 'm.glb'), faces, pic, {k: 1.0 for k in faces})
    assert deck.clear_things(path, {(1, 1)}) == 1
    left = [(mat, t) for _, mat, t in world_fit.glb_triangles(path, materials=True)]
    assert sum('container' in m for m, _ in left) == 2 and sum('fence' in m for m, _ in left) == 2
    assert min(v[0] for m, t in left if 'container' in m for v in t) == 4.0


def test_a_deck_has_its_sea_on_a_map_that_needs_nothing_else(tmp_path):
    folder = str(tmp_path)
    fm = made_map(['W.W'], [WATER, 0x1C5, WATER], 'secondary/vermilion_city')
    water = water_scene(folder, [0, 2], -0.5)
    json.dump(dict(res=1, width=3, height=1, grid=[[0.0, 0.5, 0.0]], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(water))])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    wet_rules.apply(folder, 't', fm, log=lambda s: None)
    drawn = [t for _, _, t in world_fit.glb_triangles(os.path.join(folder, 't_water.glb'), materials=True)]
    assert any(0.5 <= sum(v[0] for v in t) / 3 <= 1.5 for t in drawn), 'sea under the deck cell'


def test_a_made_deck_is_ground_and_never_a_hole(tmp_path):
    pic = picture(tmp_path, 'floor_deck')
    path = stand_in.write_faces(str(tmp_path / 'd.glb'), dict(floor_deck=[slab(0.5, 1.5, -0.5, 0.5, 0.5)]), dict(floor_deck=pic), dict(floor_deck=1.0))
    layers, _ = harbour_rules.classes([path], 3, 1, 4)
    assert {cls for got in layers.values() for _, cls, _ in got} == {'land'}
    fm = made_map(['W.W'], [WATER, 0x1C5, WATER], 'secondary/vermilion_city')
    holes = ['0' * 12] * 4
    add, _ = late_bare.plan([], fm, holes, 4)
    assert not add, 'a deck cell no file draws is still no hole of ours'
