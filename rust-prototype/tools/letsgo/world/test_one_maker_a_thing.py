"""Trainer Tower and the Safari rest houses, one design (12-26): one maker for one FireRed thing. A thing a cell has is read from FireRed's
tile or behaviour by the makers; no hand row names a cell of these rooms."""
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))


def test_no_hand_row_names_a_cell_of_the_tower_or_a_rest_house():
    with open(os.path.join(HERE, 'dress.json'), encoding='utf-8') as f:
        rows = json.load(f).get('furnished', {})
    # the Tower's lift is not one of them: FireRed draws it on Celadon's lift layout, and its row only points there
    assert not [name for name, row in rows.items() if re.match(r'(trainer_tower|safari_\w+_rest_house)', name) and not isinstance(row, str)]


def layout(*things, wide=19, deep=17):
    """A made-up layout's tile numbers: floor, with the (x, z, tile) of `things`."""
    tiles = [[0x281] * wide for _ in range(deep)]
    for x, z, tile in things:
        tiles[z][x] = tile
    return tiles


class Cut:
    """What Pieces gives: a piece per part, its foot `low` above its room's floor."""
    size = {'pc01_': (1.0, 0.5), 'statue01_02': (0.8, 0.8)}

    def __init__(self):
        self.low, self.size = {'pc01_': 0.65}, dict(Cut.size)

    def part(self, zone, word, one=False):
        self.size.setdefault(word, (1.0, 1.0))
        return word, set(), 1, False

    def by_rule(self, kind, length=1):
        return 'flat colour', set(), 0, True

    def worn_rule(self, kind, zone, material, length=1):
        return 'worn ' + kind, set(), 0, True


def stood(tiles, held=(), **zone):
    import make_zone
    import made_tiled
    cells = zone.pop('cells', ['#' * len(tiles[0])] * len(tiles))
    rows = made_tiled.of_tiles(tiles, 'trainer_tower')['rows']
    return make_zone.furnished(dict(zone, zone='made_up', kind='room', cells=cells, tiled_rows=rows), Cut(), lambda *a: None, held=held)


def test_a_cut_part_never_hangs_or_sinks():
    import made_rooms
    [console] = stood(layout((8, 10, 0x2F0)))[0]
    assert round(console['at'][1] + 0.65, 4) == made_rooms.COUNTER, 'its foot on the counter it stands on, no gap and not inside'


def test_one_firered_thing_one_piece():
    tiles = layout((6, 9, 0x2C7), (2, 9, 0x2C7))
    assert [r['at'][0] for r in stood(tiles, held={(2, 9)})[0]] == [6.5], 'what an act, the computer or the healer makes takes no row'


def test_every_post_cell_wears_one_post():
    import made_rooms
    import made_tiled
    cells = [(3, 10, 0x388), (3, 12, 0x380), (9, 10, 0x389), (15, 16, 0x38B)]
    got = made_tiled.of_tiles(layout(*cells, (3, 9, 0x38A)), 'trainer_tower')
    assert sorted((x, z) for x, z, _, _ in got['posts']) == sorted((x, z) for x, z, _ in cells) and not got['rows']
    for x, z, radius, high in got['posts']:
        quads = made_rooms.posts([(x, z, radius, high)])
        assert all(x < p[0] < x + 1 and z < p[2] < z + 1 and 0 <= p[1] <= high for _, _, corners, _ in quads for p, _ in corners), 'in its cell'
        assert any(look == (0, 1, 0) for _, _, _, look in quads) and len([1 for q in quads if not q[3][1]]) == 8, 'round, with a top'
        assert {kind for _, kind, _, _ in quads} == {'wall'}, 'pale as FireRed draws its pillars, never the dark top of a low wall'


def test_a_post_is_domed_and_ringed_in_slate_with_an_orange_front(tmp_path, monkeypatch):
    """FireRed's post: a white dome on a grey-white foot, a dark slate ring all round and a short orange mark at the front alone,
    about a third of the post's width (BUG-5e1a7b85)."""
    import made_gates
    import made_rooms
    import make_zone
    from test_make_zone import folder, made_up
    quads = made_rooms.posts([(1, 1, 0.3, 1.0)], 1.0, True)
    of = lambda name: [[p for p, _ in corners] for _, kind, corners, _ in quads if kind == name]
    ring, mark, foot = of('band'), of('mark'), of('foot')
    assert len(ring) == 7 and len(mark) == 1 and len(foot) == 8, 'slate all round but the one front face; a foot below'
    assert all(p[2] > 1.5 for p in mark[0]), 'the orange face looks south, to the player'
    assert 0.3 < (max(p[0] for p in mark[0]) - min(p[0] for p in mark[0])) / 0.6 < 0.45
    assert max(p[1] for q in foot for p in q) <= min(p[1] for q in ring for p in q) + 1e-9
    top = [p for _, _, corners, look in quads if look == (0, 1, 0) for p, _ in corners]
    assert max(abs(p[0] - 1.5) for p in top) < 0.2, 'a top narrower than the post: domed'
    model, settings, _ = made_up()
    (tmp_path / 'pieces').mkdir()
    donor = (dict(textures=model['textures'], materials=model['materials']), settings, make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', brick=(90, 60, 40, 255))))
    asked, real = [], made_gates.own
    monkeypatch.setattr(made_gates, 'own', lambda kind, length: asked.append(kind) or real(kind, length))
    zone = dict(zone='trainer_tower_1f', kind='room', cells=['#####', '#...#', '#.#.#', '#...#', '#####'])
    dress = dict(room_wall=(donor, 0, 1.0), room_counter=(donor, 0, 1.0), edges=dict(r=dict(tall=2.0)))
    make_zone.room_walls(str(tmp_path), zone, dress, zone['cells'], posts=[(2, 2, 0.3, 1.0)])
    assert {'floor_lamp', 'post_ring', 'post_foot'} <= set(asked), 'the orange of the stand\'s lamps, a slate ring, a grey foot'
    r, g, b, _ = made_gates.OWN['lamp_orange']
    assert r > 200 and 90 < g < 180 and b < 80
    ring, foot, dome = made_gates.OWN['post_ring'], made_gates.OWN['post_foot'], made_gates.OWN['wall_cap']
    assert max(ring[:3]) < 110 and sum(ring[:3]) < sum(foot[:3]) < sum(dome[:3])


def test_a_rest_house_s_counter_is_the_dressed_one():
    '''The lodge's own counter picture is one plain teal slab (BUG-5e1a7b85): the rest houses' counter wears the Center's, with its front.'''
    with open(os.path.join(HERE, 'dress.json'), encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    assert kinds['room_lodge']['counter'] == kinds['room_tower']['counter']


def test_no_bare_block_in_a_made_room():
    out = stood(layout((10, 3, 0x2E6), (11, 3, 0x2E7)))[0]
    assert [r['model'] for r in out] == ['worn rail'], 'the rail wears the counter\'s material, never our flat colour'


def test_lobby_statues_stand_on_the_counter():
    import made_rooms
    import made_tiled
    tiles = layout((7, 8, 0x2A8), (8, 8, 0x2A9), (10, 8, 0x2AA), (11, 8, 0x2AB), (15, 9, 0x2B9))
    out, _, taken = stood(tiles)
    assert sorted((r['at'][0], r['at'][1], r['at'][2]) for r in out) == [(8.0, made_rooms.COUNTER, 8.5), (11.0, made_rooms.COUNTER, 8.5), (15.5, made_rooms.COUNTER, 9.5)]
    assert not taken, 'no hole cut in the counter'
    got = made_tiled.of_tiles(tiles, 'trainer_tower')
    assert {(7, 8), (8, 8), (10, 8), (11, 8)} | {(15, 9)} <= got['counters'] and got['posts'] == []      # the lobby's partition is on the counter too (BUG-5e1a7b85)


def test_a_hung_thing_has_its_wall():
    import made_tiled
    rows = [r for name in made_tiled.SETS for _, _, r in made_tiled.SETS[name] if isinstance(r, dict) and r.get('wall')]
    assert [r['part'] for r in rows] == ['elevator01_01'], 'only the lift door hangs, on its own wall cell: no screen over the stand'


def test_a_stair_well_is_closed():
    import made_rooms
    cells = {(2, 6), (3, 6), (2, 7), (3, 7)}
    quads = made_rooms.wells(cells, 1.2)
    faces = [q for q in quads if not q[3][1]]
    assert len(faces) == 8 and all({p[1] for p, _ in q[2]} == {-1.2, 0.0} for q in faces)
    assert {q[0] for q in quads if q[3] == (0, 1, 0) and {p[1] for p, _ in q[2]} == {-1.2}} == cells, 'and a bottom'


def test_the_roof_s_wall_goes_down_and_nothing_stands_past_its_parapet():
    import made_rooms
    cells = ['#####', '#...#', '#####', '#####', '#####']
    quads = made_rooms.walls(cells, 2.6, 26.0, sky=True)
    assert max(p[2] for _, _, corners, _ in quads for p, _ in corners) <= 3.0, 'nothing past the parapet'
    assert min(p[1] for _, _, corners, _ in quads for p, _ in corners) == -made_rooms.DOWN and not any(p[1] > made_rooms.PARTITION for _, _, c, _ in quads for p, _ in c)


def test_the_lift_door_is_a_lift_door():
    for tile in (0x2C3, 0x356):
        [door] = stood(layout((13, 5, tile)))[0]
        assert door['model'] == 'elevator01_01'


def test_the_healer_stands_on_firereds_machine():
    import sys
    sys.path.insert(0, os.path.join(HERE, '..', 'layers'))
    from added import make
    lobby = layout((2, 9, 0x2C5), (3, 9, 0x2C6))
    assert make.machine_of(lobby) == [2, 9] and make.machine_of(layout()) is None
    # the lobby's machine stands one cell west of FireRed's: on FireRed's own cells the nurse (4, 9) stood in its screen (BUG-5e1a7b85)
    nurse = {"npcs": [{"local_id": 1, "graphics": "OBJ_EVENT_GFX_NURSE"}]}
    assert make.healer_cell(lobby, nurse, [], {"npc:1": (4, 9)}, set()) == [1, 9]


def test_floor_marks_and_mats_are_laid():
    import made_tiled
    marks = [(3, 12, 0x2D2), (4, 12, 0x2D3), (5, 12, 0x2D4), (10, 11, 0x2D3), (9, 15, 0x2C9)]
    rugs = [r['cells'] for r in made_tiled.of_tiles(layout(*marks), 'trainer_tower')['rows'] if r.get('rule') in ('rug', 'ball_mark')]
    assert sorted(rugs) == [[3, 12, 3, 2], [8, 15, 3, 1], [9, 11, 3, 2]]
    assert [r['cells'] for r in made_tiled.of_tiles(layout((4, 9, 0x2AB)), 'safari_zone_building')['rows']] == [[3, 9, 3, 1]]


def test_no_piece_over_a_persons_cell():
    out = stood(layout(*[(x, 9, 0x2C5) for x in (2,)], (4, 9, 0x2CC), (14, 9, 0x2AE)))[0]
    assert out == [], 'no counter part is laid over the counter, the nurse or the clerk'


def test_every_room_kind_a_tileset_wears_is_made():
    """A kind left out of `made` is drawn in our own flat colours."""
    with open(os.path.join(HERE, 'dress.json'), encoding='utf-8') as f:
        table = json.load(f)
    assert not {kind for kind in table['room_sets'].values() if kind.startswith('room')} - set(table['made'])


def test_a_rest_house_s_stools_are_round_stools_without_a_back():
    """FireRed's tile 291 is a round stool; Let's Go's swivel chair with a back stood there (BUG-5e1a7b85)."""
    import made_tiled
    rows = made_tiled.of_tiles(layout((3, 7, 0x291), (8, 7, 0x291)), 'safari_zone_building')['rows']
    assert [(r['cells'], r['from'], r['part']) for r in rows] == [([x, 7, 1, 1], 'r005r0101', 'chair05_01') for x in (3, 8)]
