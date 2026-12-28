"""Route 23: Let's Go draws a lawn terrace half a cell over ground its collision still calls walked; a ledge face stands at its edge and RED
walked shin deep under it, round Victory Road's cave (route23-walk-under-lawn)."""
import json

import make_zone

MODEL = dict(materials=[dict(name='lawn', shader='FieldGroundShader01'), dict(name='roof', shader='FieldObjectShader')])


def flat(material, x0, x1, z0, z1, y):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x0, y, z1), (x1, y, z1)
    return [(material, (a, b, c), None), (material, (b, d, c), None)]


def zone(**more):
    return dict(zone='z', cells=['......', '......'], heights=[[0] * 6, [0] * 6], **more)


def test_a_walked_cell_with_ground_drawn_half_a_cell_over_its_own_ground_is_under_a_terrace():
    faces = flat(0, 0, 6, 0, 2, 0.0) + flat(0, 0, 3, 0, 2, 0.5)
    assert make_zone.under_terrace(MODEL, faces, zone(), set()) == {(x, z) for x in range(3) for z in range(2)}
    assert make_zone.under_terrace(MODEL, faces, zone(), {(1, 0)}) == {(0, 0), (2, 0), (0, 1), (1, 1), (2, 1)}


def test_a_cell_a_terrace_covers_in_part_or_that_has_no_ground_under_it_is_left():
    assert make_zone.under_terrace(MODEL, flat(0, 0, 6, 0, 2, 0.0) + flat(0, 0, 0.6, 0, 2, 0.5), zone(), set()) == set()
    assert make_zone.under_terrace(MODEL, flat(0, 0, 6, 0, 2, 0.5), zone(), set()) == set()      # raised ground alone: the walk's height is wrong there, not this


def test_an_object_over_the_walk_a_high_cliff_and_a_door_are_no_terrace():
    ground = flat(0, 0, 6, 0, 2, 0.0)
    assert make_zone.under_terrace(MODEL, ground + flat(1, 0, 3, 0, 2, 0.5), zone(), set()) == set()
    assert make_zone.under_terrace(MODEL, ground + flat(0, 0, 3, 0, 2, 1.5), zone(), set()) == set()      # a bridge or a cliff's top: walked under
    door = zone(doors=[dict(cells=[[0, 0]])])
    assert (0, 0) not in make_zone.under_terrace(MODEL, ground + flat(0, 0, 3, 0, 2, 0.5), door, set())


def test_every_cell_a_places_scripts_name_stays_walked_the_whole_trigger_line_and_the_step_the_player_is_walked_back(tmp_path):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(
        triggers=[dict(events=['trigger:1,1'], cells=[[1, 0], [2, 0]])],
        walks=[dict(actor=255, steps=['down'], ends=[dict({'from': [1, 0], 'to': [1, 1]})]), dict(actor=1, steps=[], ends=[])])), encoding='utf-8')
    named = make_zone.scripted_of(str(tmp_path), 'z')
    assert named == {(1, 0), (2, 0), (1, 1), (2, 1)}
    assert make_zone.under_terrace(MODEL, flat(0, 0, 6, 0, 2, 0.0) + flat(0, 0, 3, 0, 2, 0.5), zone(), named) == {(0, 0), (0, 1)}
    assert make_zone.scripted_of(str(tmp_path), 'no_such_place') == set()
