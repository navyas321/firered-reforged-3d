"""The camera boxes over walked cells that ground or a house hides (BUG-5e1a7bf8, D-2069; report route23-box-design-1228). All places made
up, floors 0."""
import glob
import json
import math
import os

import numpy as np
import pytest

from world import sightline


def quad(a, b, c, d):
    return [[a, b, c], [a, c, d]]


def level(z, height, x=0, width=3):
    return quad((x, height, z), (x + width, height, z), (x + width, height, z + 1), (x, height, z + 1))


def block(x0, x1, z0, z1, top):
    """A box standing on the floor: its five faces seen."""
    a, b, c, d = (x0, 0, z0), (x1, 0, z0), (x1, 0, z1), (x0, 0, z1)
    A, B, C, D = ((p[0], top, p[2]) for p in (a, b, c, d))
    return quad(A, B, C, D) + quad(a, b, B, A) + quad(d, c, C, D) + quad(a, d, D, A) + quad(b, c, C, B)


def wall(x0, x1, z, low, high):
    return quad((x0, low, z), (x1, low, z), (x1, high, z), (x0, high, z))


def shown_by(box, tris, cell, bar=sightline.FROM):
    drawn = sightline.Drawn(tris)
    feet = sightline.feet_of(cell, None)
    return sightline.shown(drawn.near(*feet), feet, sightline.pitch_of(box), bar)


def laid(tris, cells, asking=None, own=()):
    walked = sightline.walked_of(cells)
    asking = sightline.hidden_at_play(tris, walked, None) if asking is None else asking
    return sightline.settle(tris, asking, walked, None, own)


CELLS = ['...', '###', '###', '###']
STRIP = level(0, 0.0) + level(1, 0.5) + level(2, 1.5) + level(3, 2.5) + wall(0, 3, 1, 0.0, 0.5) + wall(0, 3, 2, 0.5, 1.5) + wall(0, 3, 3, 1.5, 2.5)


def test_a_walk_behind_let_s_go_s_rising_ground_gets_a_camera_that_sees_the_whole_bag():
    cameras = sightline.of_zone(STRIP, CELLS, [[0] * 3] * 4, 'route', [])
    assert [c['box'] for c in cameras] == [[0, 0, 3, 1]], cameras
    assert all(shown_by(cameras[0], STRIP, (x, 0)) for x in range(3))
    pitch = sightline.pitch_of(cameras[0])
    assert sightline.PITCH < pitch <= sightline.STEEPEST
    _, y, z = cameras[0]['eye']
    assert abs(math.hypot(y - sightline.TARGET, z) - sightline.BOOM) < 0.01


def test_flat_ground_a_low_step_a_room_and_let_s_go_s_own_camera_ask_for_none():
    flat = level(0, 0.0) + level(1, 0.0) + level(2, 0.0) + level(3, 0.0)
    step = level(0, 0.0) + level(1, 0.5) + level(2, 0.5) + level(3, 0.5) + wall(0, 3, 1, 0.0, 0.5)
    heights = [[0] * 3] * 4
    assert sightline.of_zone(flat, CELLS, heights, 'route', []) == []
    assert sightline.of_zone(step, CELLS, heights, 'route', []) == []
    assert sightline.of_zone(STRIP, CELLS, heights, 'room', []) == []
    assert sightline.of_zone(STRIP, CELLS, heights, 'route', [dict(box=[0, 0, 3, 1])]) == []


def test_a_rock_whose_edge_runs_by_his_middle_is_cleared_for_both_shoulders():
    """Route 23 (18, 35): the rock's edge 0.1 east of RED's middle hid his west half from the waist."""
    rock = block(-4, 0.6, 1.5 + sightline.BACK, 3.1 + sightline.BACK, 3.5)
    (box,), unseen = laid(rock, ['.'])
    assert not unseen and shown_by(box, rock, (0, 0)), box
    assert 60 < sightline.pitch_of(box) <= sightline.STEEPEST + 0.01


def test_a_thing_between_two_readings_is_seen_over():
    """Five Isle Meadow (15, 16): the porch's frame, 0.05 deep, stood between two of the heights read."""
    house = quad((-3, 2.5, 1.4), (4, 2.5, 1.4), (4, 2.5, 5), (-3, 2.5, 5)) + block(-3, 4, 1.80, 1.85, 3.15)
    (box,), unseen = laid(house, ['.'])
    assert not unseen and shown_by(box, house, (0, 0)), box


def test_a_cell_half_hidden_by_a_side_asks_for_a_box():
    half = wall(-4, 0.45, 2.5, 0.0, 3.0)
    (box,), unseen = laid(half, ['.'])
    assert not unseen and shown_by(box, half, (0, 0)), box


def test_a_cell_no_eye_shows_gets_no_box_and_does_not_steepen_its_neighbours():
    face = block(-4, 4, 2.0, 2.2, 3.5)      # half a cell south of the second cell's middle
    out, unseen = laid(face, ['.', '.'])
    assert unseen == {(0, 1)}
    assert [b['box'] for b in out] == [[0, 0, 1, 1]] and shown_by(out[0], face, (0, 0)), out


def test_shown_takes_the_whole_bag():
    feet = sightline.feet_of((0, 0), None)
    at = math.tan(math.radians(sightline.PITCH))

    def behind(height):      # a wall 1 south that the eye at play's pitch clears from `height` up
        drawn = sightline.Drawn(wall(-4, 4, 1.5 + sightline.BACK, 0.0, height + 1.0 * at))
        return sightline.shown(drawn.near(*feet), feet, sightline.PITCH), sightline.shown(drawn.near(*feet), feet, sightline.PITCH, sightline.IN_PART)

    assert behind(0.82) == (False, True)
    assert behind(0.55) == (True, True)


def test_the_proof_takes_the_box_the_game_takes():
    """riding.rs camera_in: the smallest box that holds the cell, not the highest eye: a box of one cell with a low eye in a stretch whose
    eye is high gets the cell's own box."""
    rock = block(-4, 0.6, 1.5 + sightline.BACK, 3.1 + sightline.BACK, 3.5)
    low = dict(sightline.row([(0, 0)], 40), box=[0, 0, 1, 1])
    out, unseen = sightline.settle(rock, [(0, 0), (1, 0)], [(0, 0), (1, 0)], None, [low])
    assert sightline.taken(out + [low], (0, 0)) is low or shown_by(sightline.taken(out + [low], (0, 0)), rock, (0, 0))
    out, _ = sightline.settle(rock, [(1, 0)], [(0, 0), (1, 0)], None)
    assert all(shown_by(sightline.taken(out, c), rock, c) for c in ((0, 0), (1, 0)) if sightline.taken(out, c))


def test_a_cell_hidden_by_a_house_s_own_model_is_found_as_one_hidden_by_ground_is(tmp_path, monkeypatch):
    """BUG-5e1a7c0f, Six Island (18, 12): the roof of the house south of the Mart's street hid all of RED."""
    import json

    import make_zone
    cells = ['...', '...', '###', '###', '###']
    roof = quad((0, 3.5, 3), (3, 3.5, 3), (3, 3.5, 5), (0, 3.5, 5))
    heights = [[0] * 3 for _ in cells]
    got = sightline.of_houses(np.array(roof, float), cells, heights)
    assert got and got[0]['box'][3] <= 2 and sightline.pitch_of(got[0]) > sightline.PITCH, got
    assert sightline.of_houses([], cells, heights) == []
    (tmp_path / 'zones').mkdir()
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: [('roof', np.array(roof, float))])
    zone = dict(zone='isle', cells=cells, heights=heights)
    house = dict(model='pieces/h.glb', at=[0, 0, 0], house='isle:door:0')
    out = make_zone.viewed_over_houses(str(tmp_path), 'isle', zone, [house], lambda line: None)
    assert out['cameras'] == got and json.loads((tmp_path / 'zones' / 'isle.json').read_text())['cameras'] == got
    theirs = dict(got[0], box=[0, 0, 1, 1], eye=[0, 99, 1], look=[-0.002, -2.765])
    kept = make_zone.viewed_over_houses(str(tmp_path), 'isle', dict(zone, cameras=[theirs]), [house], lambda line: None)['cameras']
    assert kept[0] == theirs and len(kept) > 1, 'Let\'s Go\'s own camera stays, ours beside it'
    assert make_zone.viewed_over_houses(str(tmp_path), 'isle', out, [house], lambda line: None) == out


def test_a_cell_behind_our_house_that_a_camera_box_reaches_stays_walked(tmp_path, monkeypatch):
    """D-2074: of the cells a house we stand hides, only those no camera can show RED on are shut."""
    import make_zone
    cells = ['.......'] * 5 + ['#######'] * 4
    roof = np.array(quad((0, 3.0, 5), (7, 3.0, 5), (7, 3.0, 9), (0, 3.0, 9)), float)
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: [('roof', roof)])
    zone = dict(kind='town', cells=cells, heights=[[0] * 7 for _ in cells])
    house = dict(model='pieces/h.glb', at=[0, 0, 0], house='isle:door:0')
    shut = make_zone.behind_houses(str(tmp_path), 'isle', zone, [house])
    assert not {c for c in shut if c[1] < 4}, shut
    under = np.array(quad((0, 3.0, 3), (7, 3.0, 3), (7, 3.0, 9), (0, 3.0, 9)), float)
    assert (3, 3) not in sightline.reached(under, [(3, 3)], zone['heights']), 'a roof over the cell itself'


WORLD = os.environ.get('FIRERED_MADE_WORLD')


@pytest.mark.skipif(not WORLD, reason='FIRERED_MADE_WORLD names no made world')
def test_every_walked_cell_in_a_box_of_ours_is_shown_or_listed():
    """3.3 step 4 over every made out-of-doors zone: the box the game takes shows RED, and a walked cell no eye shows stands in
    hidden_walks.json."""
    import make_zone
    with open(os.path.join(os.path.dirname(__file__), 'hidden_walks.json'), encoding='utf-8') as f:
        listed = {(r['place'], tuple(r['cell'])) for r in json.load(f)}
    found = {}
    for path in sorted(glob.glob(os.path.join(WORLD, 'zones', '*.json'))):
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        name = zone['zone']
        models = os.path.join(WORLD, 'models', name + '.json')
        ours = [c for c in zone.get('cameras', []) if c.get('look') == [sightline.TARGET, 0.0] and c.get('fov') == sightline.FOV and c['eye'][0] == 0.0]
        if zone.get('kind') not in ('town', 'route') or not ours or not os.path.isfile(models):
            continue
        with open(models, encoding='utf-8') as f:
            pieces = json.load(f)['pieces']
        drawn = sightline.Drawn(sightline.drawn_of(make_zone.drawn_around(WORLD, name, zone, pieces)))
        for c in sightline.walked_of(zone['cells']):
            box = sightline.taken(zone['cameras'], c)
            if box not in ours or (name, c) in listed:
                continue
            feet = sightline.feet_of(c, zone.get('heights'))
            if not sightline.shown(drawn.near(*feet), feet, sightline.pitch_of(box), sightline.IN_PART):
                found.setdefault(name, []).append(c)
    assert not found, found


def test_a_box_starts_to_rise_a_cell_before_the_cell_that_needs_it():
    """BUG-5e1a7bf8, Route 23 (12,19): the game takes a box by the cell he is in and eases the eye from there, so a box over the hidden cells
    alone left him behind the ledge for the first steps of the walk into it."""
    rock = block(-4, 4, 3.6, 3.8, 2.4)      # hides the second cell south from play's eye, not the first
    cells = ['.', '.', '#', '#']
    assert sightline.hidden_at_play(rock, sightline.walked_of(cells), None) == [(0, 1)]
    out, unseen = laid(rock, cells)
    assert not unseen and [b['box'] for b in out] == [[0, 0, 1, 2]], out
    assert all(shown_by(sightline.taken(out, c), rock, c) for c in ((0, 0), (0, 1)))


def test_a_walk_that_goes_on_past_a_box_and_round_its_corner_is_seen_from_above(tmp_path, monkeypatch):
    """BUG-5e1a7bf8 (places, 12-28): nine walked cells stood one step past Let's Go's camera box, along its side or at its corner, where play's
    own eye does not show RED. Here the box holds (0, 0); the walk runs two cells east of it and on one row south round the corner."""
    import make_zone
    cells = ['....##', '##..##', '######', '######']
    face = block(-1, 6, 2.6, 3.0, 2.5)      # a face 2.5 high south of the walk: play's eye does not clear it
    hidden = sightline.hidden_at_play(face, sightline.walked_of(cells), None)
    theirs = dict(sightline.row([(0, 0)], 65), eye=[0, 99.0, 1.0], look=[-0.002, -2.765])
    assert {(1, 0), (2, 0), (3, 0), (2, 1), (3, 1)} <= set(hidden), hidden
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'isle.glb').write_bytes(b'')
    monkeypatch.setattr(make_zone.unseen, 'parts', lambda path: [('rock', np.array(face, float))])
    zone = dict(zone='isle', cells=cells, heights=None, cameras=[theirs])
    out = make_zone.viewed_over_houses(str(tmp_path), 'isle', zone, [], lambda line: None)
    drawn = sightline.Drawn(face)
    for c in ((1, 0), (2, 0), (3, 0), (2, 1), (3, 1)):
        box = sightline.taken(out['cameras'], c)
        assert box and box is not theirs and shown_by(box, face, c), (c, out['cameras'])
    assert theirs in out['cameras'], "Let's Go's own camera stays"


@pytest.mark.parametrize('name, cells', [('road010_2', [(14, 21), (15, 21)]), ('road012', [(14, 19)]), ('road023', [(12, 129)]), ('road023_2', [(19, 23)]),
                                         ('resort_gorgeous', [(44, 3), (43, 4), (44, 4)]), ('sevault_canyon', [(3, 11)])])
def test_the_named_edge_cells_are_seen(name, cells, monkeypatch):
    """The places agent's nine cells, with the pieces the standing world placed there (models/<zone>.json)."""
    import json
    import os

    import game_files
    import make_zone
    import standing_world
    world = os.path.join(game_files.named('FIRERED_STANDING_WORLD'), 'assets', 'letsgo', 'world')
    with standing_world.reading(world):      # never halfway through a run's swap
        path = os.path.join(world, 'zones', name + '.json')
        if not os.path.isfile(path):
            pytest.skip('no standing world')
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        with open(os.path.join(world, 'models', name + '.json'), encoding='utf-8') as f:
            placed = json.load(f)['pieces']
        monkeypatch.setattr(make_zone, 'write', lambda *a: None)
        out = make_zone.viewed_over_houses(world, name, zone, placed, lambda line: None)
        drawn = sightline.Drawn(sightline.drawn_of(make_zone.drawn_around(world, name, zone, placed)))
    for c in cells:
        feet = sightline.feet_of(c, zone.get('heights'))
        box = sightline.taken(out['cameras'], c)
        if sightline.asked(drawn, feet, sightline.PITCH)[0] is None:
            continue      # no eye up to the steepest shows him: road012 (14, 19) under a roof, sevault (3, 11) with his bag (D-2074's case)
        pitch = sightline.pitch_of(box) if box else sightline.PITCH
        assert sightline.shown(drawn.near(*feet), feet, pitch, sightline.IN_PART), (name, c, box)


def test_red_s_bag_stands_toward_the_eye_of_his_cell_s_middle():
    """BUG-5e1a7c12, Four Island (14, 10): the sum drew RED's lines through his cell's middle and said the whole bag showed, the picture a
    strip of it. His back stands BACK nearer the eye (red.glb: the bag to 0.21), and at 66 degrees that is half a cell of height."""
    edge = wall(-3, 4, 0.9, 0.0, 1.4)      # 0.4 south of his middle: a line from the bag's lower edge at the middle passes over it
    drawn = sightline.Drawn(edge)
    feet = sightline.feet_of((0, 0), None)
    assert not sightline.shown(drawn.near(*feet), feet, 66), 'the bag is behind the edge'
    assert sightline.shown(sightline.Drawn(wall(-3, 4, 0.9, 0.0, 0.9)).near(*feet), feet, 66), 'a lower edge leaves it seen'


def test_a_cell_the_layer_opens_behind_a_bank_gets_a_camera_box(tmp_path, monkeypatch):
    """BUG-5e1a7bf8, Safari (21, 27): the layer opens the meadow's pens, the zone holds them shut, and no box rule looked at them."""
    import json

    import make_zone
    bank = wall(-1, 4, 1.4, 0.0, 1.6)      # south of the first row
    monkeypatch.setattr(make_zone, 'drawn_around', lambda *a: [('cliff', np.array(bank, float))])
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'meadow.json').write_text(json.dumps({'open': [[1, 0]]}))
    zone = {'cells': ['###', '...'], 'heights': [[0] * 3] * 2, 'kind': 'route'}
    out = make_zone.viewed_over_houses(str(tmp_path), 'meadow', zone, [], lambda line: None)
    boxes = out.get('cameras', [])
    assert boxes and shown_by(sightline.taken(boxes, (1, 0)), bank, (1, 0)) and out['cells'] == zone['cells'], boxes


def test_a_tree_crown_does_not_raise_the_view_because_that_is_lets_gos_look_d_2130():
    crown = np.array(block(-1, 2, 0.9, 0.0, 4.0), float)
    assert len(sightline.drawn_of([('tree004_sha', crown), ('area02_tree2_tree_miki', crown)])) == 0
    assert len(sightline.drawn_of([('rock', crown)])) == len(crown)
