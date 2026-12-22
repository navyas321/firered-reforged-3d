"""route11-counter-fins, warden-bookcases-low: the gate houses' counter and the Warden's bookcases are made by rule."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')


def test_the_gate_houses_counters_and_the_wardens_bookcases_are_made_by_rule(tmp_path):
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        data = json.load(f)
    for room in ('Route11_EastEntrance_1F', 'Route15_WestEntrance_1F', 'Route16_NorthEntrance_1F', 'Route18_EastEntrance_1F'):
        assert R.made_how(data, room, 'counter') == 'counter', room
    assert R.made_how(data, 'FuchsiaCity_WardensHouse', 'bookshelf') == 'shelf'
    size, ys = R.MAKERS['shelf'](str(tmp_path / 's.glb'), 5.0, 1.0)
    assert ys[1] > 1.4 and size[0] > 4.8, (size, ys)


def test_the_pewter_museums_reception_counter_is_made_by_rule():
    # BUG-ef153623: the run cut from the Museum's own counter has one long side half open, so the counter stood with no front.
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        assert R.made_how(json.load(f), 'PewterCity_Museum_1F', 'counter') == 'counter'
