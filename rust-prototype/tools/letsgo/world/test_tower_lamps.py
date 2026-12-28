import json

import make_zone
import sinnoh_dress


def tiles():
    """The stand's three rows at (2, 2) of a floor: its front's middle (0x382) is at (3, 4)."""
    rows = [[0x2FA] * 6 for _ in range(6)]
    rows[4][2:5] = [0x2FB, 0x382, 0x2FD]
    return rows


def test_a_tower_floor_s_stand_lights_as_many_lamps_as_its_floor(tmp_path):
    """FireRed draws 1 to 8 orange dots on the stand: the floor one is on (BUG-5e1a7b85)."""
    top = make_zone.made_rooms.COUNTER
    for floor, want in ((1, [1]), (3, [1, 2]), (5, [3, 2]), (8, [4, 4])):
        pieces, files = make_zone.tower_lamps(str(tmp_path), dict(zone='trainer_tower_%df' % floor), tiles())
        rows = sorted({p['at'][2] for p in pieces})
        assert [sum(p['at'][2] == z for p in pieces) for z in rows] == want, floor
        assert all(p['at'][1] == top and 2.0 <= p['at'][0] <= 5.0 and 3.0 <= p['at'][2] <= 4.0 and p['ours'] is True for p in pieces), pieces
        assert len({p['model'] for p in pieces}) == 1 and pieces[0]['model'] in files


def test_no_other_place_has_lamps(tmp_path):
    assert make_zone.tower_lamps(str(tmp_path), dict(zone='trainer_tower'), tiles()) == ([], set())
    assert make_zone.tower_lamps(str(tmp_path), dict(zone='trainer_tower_2f'), [[0] * 4] * 4) == ([], set())


def test_the_second_dress_leaves_the_stand_s_lamps_standing(tmp_path):
    """Brilliant Diamond's floor stands in the made floor's place (sinnoh_dress.undressed): the lamps are not floor."""
    pieces, _ = make_zone.tower_lamps(str(tmp_path), dict(zone='trainer_tower_5f'), tiles())
    listed = tmp_path / 'models' / 'trainer_tower_5f.json'
    listed.parent.mkdir(exist_ok=True)
    listed.write_text(json.dumps(dict(pieces=[dict(model='floor.glb', dress='floor'), *pieces])), encoding='utf-8')
    sinnoh_dress.undressed(str(tmp_path), 'trainer_tower_5f', shell=False)
    assert json.loads(listed.read_text(encoding='utf-8'))['pieces'] == pieces
