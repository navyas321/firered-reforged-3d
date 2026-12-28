"""Brilliant Diamond's dress takes the place of the first dress's FLOOR alone: it took every row marked `dress` but the walls, and with them
the steps of every flight and the edges of a mass (BUG-5e1a7bf0, Mt. Ember and Navel Rock)."""
import json

import make_zone
import sinnoh_dress

CUTS = {part: ('pieces/%s.glb' % part, 0.0) for part in ('left', 'middle', 'right', 'narrow_left', 'narrow_right')}
ZONE = dict(kind='route', cells=['#.#', '#.#', '#.#', '#.#'], floor=[' g ', ' x ', ' x ', ' g '], floor_kinds={'x': 'stairs', 'g': 'grass'},
            walls=['r r'] * 4, heights=[[200] * 3, [200] * 3, [100] * 3, [100] * 3])


def test_a_dressed_summit_keeps_its_steps_and_edges_and_loses_the_floor_s_rows(tmp_path):
    steps = make_zone.stair_pieces(ZONE, CUTS)
    edge = dict(model='pieces/edge.glb', at=[0.5, 0, 0.5], turn=0, scale=[1, 1, 1], dress=True)
    floor = dict(model='pieces/floor.glb', at=[1.5, 0, 1.5], turn=0, scale=[1, 1, 1], dress='floor')
    listed = tmp_path / 'models' / 'summit.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=[floor, edge, *steps])), encoding='utf-8')
    sinnoh_dress.undressed(str(tmp_path), 'summit', shell=False)
    assert steps and json.loads(listed.read_text(encoding='utf-8'))['pieces'] == [edge, *steps]


def test_the_made_ground_says_which_of_its_pieces_is_floor(tmp_path, monkeypatch):
    worn = []
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor: worn.append(sorted(shapes)))
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='piece', dress=True), set()))
    zone = dict(kind='route', cells=['#..'], walls=['r  '])
    pieces, _ = make_zone.ground_of_place(str(tmp_path), zone, {'ground': [(('donor',), dict(ground=1, wall=2, lid=2))]})
    assert sorted(zip([p['dress'] for p in pieces], worn)) == [('floor', ['grass']), ('wall', ['lid', 'wall'])]


def test_a_floor_tile_of_the_first_dress_says_it_is_floor():
    rows = make_zone.dressed(dict(zone='c', kind='room', cells=['..']), dict(floor=dict(ground='pieces/tile.glb')))
    assert rows and {r['dress'] for r in rows} == {'floor'}
