"""kp-room-furniture (tour 1.3.2 no. 337): the Trainer Tower's terminal with lights (metatiles 2f0, 2f8) stands on the floor beside the counter. Read as a wall
monitor it was drawn as a flat television standing on a block of wall. It is a computer, made by rule on its cells in every Tower room."""
import json
import os

PROTO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))


def load(name):
    with open(os.path.join(PROTO, name), encoding='utf-8') as f:
        return json.load(f)


def test_the_towers_terminal_is_a_computer_made_by_rule():
    rows = [r for r in load('room-kinds.json')['rows'] if r['tileset'] == 'secondary/trainer_tower' and '2f0' in r['ids']]
    assert [r['kind'] for r in rows] == ['computer'], rows
    made = {r['map'] for r in load('rooms.json')['made_by_rule'] if r['kind'] == 'computer' and r['how'] == 'pc'}
    towers = {m for m, plan in load('room-plans.json')['rooms'].items() if m.startswith('TrainerTower') and any(t['kind'] == 'computer' for t in plan)}
    assert 'TrainerTower_Lobby' in towers and towers <= made, sorted(towers - made)
