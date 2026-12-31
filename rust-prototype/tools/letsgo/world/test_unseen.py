"""No shut cell looks like the walked floor beside it (world/unseen.py)."""
import json
import os

import numpy as np
import pytest

from world import unseen

MADE = os.environ.get('FIRERED_MADE_WORLD')


def flat(x, z, y=0.0):
    a, b, c, d = (x, y, z), (x + 1, y, z), (x + 1, y, z + 1), (x, y, z + 1)
    return np.array([[a, b, c], [a, c, d]], float)


def test_a_shut_cell_floored_as_its_walked_neighbour_is_unseen():
    zone = dict(cells=['.###.', '.....'], doors=[])
    walked, shut = unseen.rows_of(zone, [{}])
    assert shut == {(1, 0), (2, 0), (3, 0)}
    drawn = [('floor', np.concatenate([flat(x, z) for x in range(5) for z in (0, 1) if (x, z) not in ((2, 0), (3, 0))])),
             ('water', flat(2, 0)), ('floor', flat(3, 0, -0.5))]
    tops = unseen.tops(drawn, shut | walked)
    assert unseen.alike(sorted(shut), walked, tops) == [(1, 0)], 'another material and a step down are seen'


def test_layers_shut_and_open_cells_and_what_holds_one():
    zone = dict(cells=['.#.', '...'], doors=[dict(cells=[[0, 0]])])
    layer = dict(open=[[1, 0]], blocked=[dict(cell=[2, 1], what='tree')], cells={'npc:1': [1, 1]}, stands=[[2, 0]])
    walked, shut = unseen.rows_of(zone, [layer])
    assert (1, 0) in walked and shut == {(2, 1)}
    assert unseen.held([layer], zone) == {(1, 1), (2, 0), (0, 0)}


def test_two_grounds_the_second_dress_paints_as_one_floor_hide_a_shut_cell(tmp_path, monkeypatch):
    """BUG-5e1a7c46: Mt. Ember's (27,49) is soil beside a walked way of sand at the first dress, and one brown floor where the second dress
    draws the set's on those faces: nothing was stood on it. A place out of doors with a second dress is judged by the drop alone."""
    (tmp_path / 'layers').mkdir()
    zone = dict(zone='mt', kind='route', cells=['...', '.#.', '...'], doors=[])
    drawn = [('sand', np.concatenate([flat(x, z) for x in range(3) for z in range(3) if (x, z) != (1, 1)])), ('soil', flat(1, 1))]
    monkeypatch.setattr(unseen, 'parts', lambda path: drawn)
    monkeypatch.setattr(unseen, 'stood', lambda t, row: t)
    cells = lambda: unseen.cells(str(tmp_path), 'mt', zone, [dict(model='floor.glb')], [], own=False)
    (tmp_path / 'layers' / 'mt.json').write_text('{}', encoding='utf-8')
    assert cells() == [], 'another ground is seen'
    (tmp_path / 'layers' / 'mt.json').write_text('{"dress2": {"set": "cave", "grade": "B"}}', encoding='utf-8')
    assert cells() == [(1, 1)]


# Cells the rules leave, by place, each for a reason no rule of the rock's takes (made-ground design thin rims, section 8):
LEFT = {
    'sevault_canyon': 1,      # (8,17): beside gate D's mouth, under the reach of Let's Go's gate but not under what the count asks for
}


@pytest.mark.skipif(not MADE, reason='FIRERED_MADE_WORLD names no made world')
def test_no_made_place_has_a_wall_one_cannot_see():
    found = {}
    for file in sorted(os.listdir(os.path.join(MADE, 'zones'))):
        name = file[:-len('.json')]
        listed = os.path.join(MADE, 'models', name + '.json')
        if not os.path.isfile(listed):
            continue
        with open(listed, encoding='utf-8') as f:
            made = json.load(f)
        with open(os.path.join(MADE, 'zones', file), encoding='utf-8') as f:
            zone = json.load(f)
        left = unseen.cells(MADE, name, zone, made.get('pieces', []), made.get('solid', []), ledge=zone.get('kind') in ('town', 'route'))
        # a ledge's rim over water is seen by its drop and takes no block (the maker passes it on as `rim`), so it is no unseen wall
        rimmed = unseen.rims(MADE, name, zone, left) if left else set()
        left = [c for c in left if c not in rimmed]
        if left:
            found[name] = len(left)
    assert found == LEFT, '%d cells in %d places: %s' % (sum(found.values()), len(found), sorted(found.items(), key=lambda i: -i[1]))


def test_the_made_place_s_own_files_are_read(tmp_path):
    """A shut cell with a placed floor like its neighbour's is found; one with a thing over it is not."""
    os.makedirs(tmp_path / 'layers')
    (tmp_path / 'layers' / 'z.json').write_text('{}', encoding='utf-8')
    zone = dict(cells=['.##'], doors=[])
    drawn = [dict(model='floor', at=[x, 0, 0]) for x in range(3)]
    read = lambda path: [('grass', flat(0, 0))]
    real, unseen.parts = unseen.parts, read
    try:
        assert unseen.cells(str(tmp_path), 'z', zone, drawn, [], own=False) == [(1, 0)]
        assert unseen.cells(str(tmp_path), 'z', zone, drawn, [[1, 0, 100]], own=False) == []
    finally:
        unseen.parts = real


def test_a_cell_something_else_lies_over_takes_no_wall_s_block():
    """The S.S. Anne's pier (BUG-3a6e2412): the dock truck's third cell, holding no person, was walled with the plain room's block, a mint
    slab where the truck belongs."""
    layer = dict(cells={}, blocked=[dict(cell=[2, 0], what='truck'), dict(cell=[3, 0], what='water behind the rocks'),
                                    dict(cell=[4, 0], what='under the computer'), dict(cell=[5, 0], what='rock')])
    assert unseen.held([layer], {}) == {(2, 0), (3, 0), (4, 0)}


def test_a_wall_firered_does_not_draw_takes_no_block(tmp_path):
    """KOGA's maze (BUG-5e1a7b73): 68 mint blocks stood where FireRed and Let's Go both draw nothing."""
    os.makedirs(tmp_path / 'layers')
    (tmp_path / 'layers' / 'z.json').write_text('{"unseen_walls": true}', encoding='utf-8')
    drawn = [dict(model='floor', at=[x, 0, 0]) for x in range(3)]
    real, unseen.parts = unseen.parts, lambda path: [('grass', flat(0, 0))]
    try:
        assert unseen.cells(str(tmp_path), 'z', dict(cells=['.##'], doors=[]), drawn, [], own=False) == []
    finally:
        unseen.parts = real


def test_the_rim_of_a_ledge_is_seen_by_the_drop_beside_it():
    """BUG-5e1a7b72, Seafoam B4F: Let's Go's ledge rim, floored as the walk on it and dropping to the walk beside it, took a block
    that stuck up over the floor with a white slit beside the ledge's end."""
    floor = lambda y: ('ice', y)
    walked, shut = {(0, 0), (2, 0)}, {(1, 0)}
    assert unseen.alike(sorted(shut), walked, {(0, 0): floor(1.0), (1, 0): floor(1.0), (2, 0): floor(0.25)}) == []
    assert unseen.alike(sorted(shut), walked, {(0, 0): floor(1.0), (1, 0): floor(1.0), (2, 0): floor(1.0)}) == [(1, 0)]


def test_a_rim_of_let_s_go_s_own_ledge_over_water_is_seen_by_its_drop(tmp_path, monkeypatch):
    """A block stood there read as a slab on the ledge (BUG-5e1a7b72, Seafoam B4F (14,18))."""
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'cave.glb').write_bytes(b'')
    own = [('cliff', np.concatenate([flat(0, 0, 1.0), flat(2, 0, 1.0), flat(4, 0, -0.5)])), ('water', flat(1, 0, -0.5))]
    monkeypatch.setattr(unseen, 'parts', lambda path: own)
    zone = dict(kind='cave', cells=['#~#.#~'], heights=[[100, -50, 100, 100, -50, -50]])
    cells = [(0, 0), (2, 0), (4, 0)]
    assert unseen.rims(str(tmp_path), 'cave', zone, cells) == {(0, 0), (2, 0)}, '(4, 0) lies level with its water'
    assert unseen.rims(str(tmp_path), 'cave', dict(zone, kind='town'), cells) == set(), 'out of doors the shore keeps its hedge'
    assert unseen.rims(str(tmp_path), 'none', zone, cells) == set(), 'a place with no model of its own has no ledge of its own'


def test_a_block_stands_on_the_ground_let_s_go_draws_in_a_shut_cell(tmp_path, monkeypatch):
    """Seafoam B3F (10, 5): a shut cell's height is 0, Let's Go's ledge there stands 0.91: the block stood at 0 was buried under it."""
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'cave.glb').write_bytes(b'')
    monkeypatch.setattr(unseen, 'parts', lambda path: [('ledge', np.concatenate([flat(0, 0, 0.91), flat(1, 0, -0.5)]))])
    zone = dict(kind='cave', cells=['###'], heights=[[0, 0, 40]])
    stood = unseen.on_ground(str(tmp_path), 'cave', zone, [(0, 0), (1, 0), (2, 0)])
    assert stood['heights'] == [[91, 0, 40]], 'raised to the drawn ground, never lowered, left where nothing is drawn'
    assert zone['heights'] == [[0, 0, 40]], 'the zone of the world is not changed'
    assert unseen.on_ground(str(tmp_path), 'none', zone, [(0, 0)]) is zone, 'a place with no model of its own stands its blocks as before'


def test_nothing_of_ours_stands_up_a_wall_under_a_harbour_s_deck(tmp_path):
    """Birth Island: a hedge grew through the plank deck behind the ferry house: its hall's cell was a wall nobody saw (BUG-4fde4428)."""
    os.makedirs(tmp_path / 'layers')
    (tmp_path / 'layers' / 'z.json').write_text('{}', encoding='utf-8')
    door = dict(id='d', cells=[[1, 0]], dir='south', to='x_harbor')
    zone = dict(cells=['...', '.##', '...'], doors=[door])
    drawn = [dict(model='floor', at=[x, 0, 1]) for x in range(3)]
    real, unseen.parts = unseen.parts, lambda path: [('grass', flat(0, 0))]
    try:
        assert unseen.cells(str(tmp_path), 'z', zone, drawn, [], own=False) == []
        assert unseen.cells(str(tmp_path), 'z', dict(zone, doors=[], hall_deck=[[1, 1, 0]]), drawn, [], own=False) == []
        assert unseen.cells(str(tmp_path), 'z', dict(zone, doors=[]), drawn, [], own=False) == [(1, 1)]
    finally:
        unseen.parts = real



def test_a_walked_cell_something_stands_over_is_told(tmp_path, monkeypatch):
    """The other way round (unseen.covered): a block over the whole cell is told; a bough over one corner and a flower bed are not."""
    zone = dict(cells=['....'], heights=[[0] * 4])
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text('{}')
    drawn = dict(block=('wall', flat(0, 0, 1.0)), bough=('tree', flat(1, 0, 1.0) * np.array([0.5, 1, 0.5]) + np.array([0.5, 0, 0])),
                 bed=('flower01', flat(2, 0, 0.6)), high=('arch', flat(3, 0, 4.0)))
    monkeypatch.setattr(unseen, 'parts', lambda path: [drawn[os.path.basename(path)]])
    assert unseen.covered(str(tmp_path), 'z', zone, [dict(model=n, at=[0, 0, 0]) for n in drawn]) == {(0, 0): (1.0, 'wall')}


# Walked cells that look shut, as run 2's world stands (head 77564a06ab), not yet mended. The places of our making, cell by cell: the Ember
# Spa's water (one wades in it), a roof's eave on Two Island.
OURS = {
   
    'kindle_road_ember_spa': [(11, 11), (12, 11), (13, 11), (14, 11), (11, 12), (12, 12), (13, 12), (14, 12), (15, 12), (12, 13), (14, 13), (15, 13), (11, 14), (12, 14), (13, 14), (14, 14), (15, 14)],
    'two_island': [(28, 2), (29, 2)],
}
# Let's Go's own zones, by count: road023 and road023_2 a second ground half a cell over the walk (to be seen in a still), gogo_park01 no
# place of FireRed's, the rest boughs, fences and signs as Let's Go stands them.
LETS_GO = {
    'five_island_center': 2, 'forest001': 2, 'four_island_center': 2, 'gogo_park01': 95, 'r003pc01': 1, 'r009pc01': 1, 'r011g0101': 1,
    'r012g0101': 1, 'r015g0101': 2, 'r018g0101': 1, 'r023d0101': 2, 'r023d0102': 4, 'r023d0103': 2, 'road001': 8, 'road002_1': 3,
    'road002_2': 2, 'road003': 4, 'road004_2': 7, 'road005': 8, 'road006': 3, 'road007': 3, 'road008': 7, 'road009': 1, 'road010_1': 1,
    'road010_2': 2, 'road011_1': 5, 'road012': 2, 'road013': 5, 'road014': 8, 'road015_1': 2, 'road016_2': 1, 'road020': 2, 'road022': 8,
    'road023': 20, 'road023_2': 43, 'road024': 4, 'road025': 6, 'seven_island_center': 2, 'six_island_center': 2, 't002pc01': 1,
    't003pc01': 1, 't003r0101': 4, 't004d0101': 1, 't004gym01': 1, 't004pc01': 1, 't005pc01': 1, 't005r0305': 1, 't005r0306': 1,
    't006pc01': 1, 't007gym01': 1, 't007pc01': 1, 't007r0101': 1, 't007r0102': 5, 't007r0103': 5, 't007r0502': 2, 't007r0503': 2,
    't007r0504': 2, 't007r0505': 2, 't008pc01': 1, 't009pc01': 1, 't009r0101': 1, 't009r0201': 1, 't009r0202': 2, 't010champ01': 1,
    't010champ06': 1, 't011pc01': 1, 't011r0101': 1, 'three_island_center': 2, 'town002': 3, 'town003': 7, 'town004': 2, 'town007': 2,
    'town009': 1, 'town011': 3, 'two_island_center': 2,
}


@pytest.mark.skipif(not MADE, reason='FIRERED_MADE_WORLD names no made world')
def test_no_walked_cell_looks_shut():
    ours, theirs = {}, {}
    for file in sorted(os.listdir(os.path.join(MADE, 'zones'))):
        name = file[:-len('.json')]
        listed = os.path.join(MADE, 'models', name + '.json')
        if not os.path.isfile(listed):
            continue
        with open(listed, encoding='utf-8') as f:
            made = json.load(f)
        with open(os.path.join(MADE, 'zones', file), encoding='utf-8') as f:
            zone = json.load(f)
        found = sorted(unseen.covered(MADE, name, zone, made.get('pieces', [])), key=lambda c: (c[1], c[0]))
        if found and zone.get('source'):
            theirs[name] = len(found)
        elif found:
            ours[name] = found
    assert ours == OURS and theirs == LETS_GO, (ours, theirs)
