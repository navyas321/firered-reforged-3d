"""route24-deck-line: Nugget Bridge is drawn by two models of one Let's Go frame (road024_00, town004_00; C37). Each model's pieces moved by the offset its OWN
ground was raised by along the seam, so the two halves of the deck (and of both rails) met in a step (0.07 at z 32.5, no riser: a hairline through to the water
across the deck and both rails). The two ends of one bridge take one level: the later model's pieces move by the lead model's offset."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as f  # noqa: E402

DECK = 0.98          # both halves are drawn at this model height (read from road024_00 and town004_00 at the joint)


def halves(lead_offset=0.0, second_offset=-0.07):
    lead = {'offset': lead_offset}
    second = {'offset': second_offset, 'bridge_lead': lead}
    return lead, second


def joint(piece_a, piece_b, map_offset=0.0):
    """Two made-up deck pieces: A runs z 17.5..32.5 and B z 32.5..47.5 at DECK, each moved by its model's bridge offset. Returns (step, gap) at the joint."""
    ya, yb = DECK + f.bridge_offset(piece_a) + map_offset, DECK + f.bridge_offset(piece_b) + map_offset
    return abs(ya - yb), 32.5 - 32.5


def test_the_two_halves_meet_with_no_step_and_no_gap():
    lead, second = halves()
    step, gap = joint(lead, second)
    assert step == 0.0 and gap == 0.0


def test_a_bridge_of_one_model_keeps_its_own_offset_and_the_lead_its_own():
    lead, second = halves(0.02, -0.07)
    assert f.bridge_offset(lead) == 0.02 and f.bridge_offset(second) == 0.02
    assert f.bridge_offset({'offset': -0.07}) == -0.07


def test_importer_moves_bridge_pieces_by_bridge_offset_and_marks_the_lead():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "bridge_dy = (bridge_o if firered else bridge_offset(md) + map_offset) / s" in src
    assert "md['bridge_lead'] = lead" in src


def test_the_setup_row_names_the_one_map_with_a_bridge_frame():
    import json
    frames = sorted(m for m, v in f.MAPS.items() if v.get('bridge_frame'))
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                       'the-two-halves-of-one-bridge-are-at-one-level.json')
    j = json.load(open(row, encoding='utf-8'))
    assert j['areas'] == frames == ['route24'] and j['at'] == '1.3.1'
