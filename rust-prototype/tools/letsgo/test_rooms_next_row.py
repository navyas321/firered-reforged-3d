"""The Setup row of rooms-next names every room it changes, read from the plans and the rooms table: the papers rooms, the rooms whose made computer covers more
than one cell, Oak's Lab's ball machine and the Center whose escalator is now made. usage: python -m pytest test_rooms_next_row.py"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.join(HERE, '..', '..')


def read(*path):
    with open(os.path.join(PROTO, *path), encoding='utf-8') as f:
        return json.load(f)


def test_the_row_names_every_room_that_changes():
    plans, made = read('room-plans.json')['rooms'], read('rooms.json')['made_by_rule']
    want = {m for m, pieces in plans.items() if any(p['kind'] == 'papers' for p in pieces)}
    assert len(want) == 8, sorted(want)
    want |= {r['map'] for r in made if r['how'] == 'pc' and any(p['kind'] == r['kind'] and len(p['cells']) > 1 for p in plans.get(r['map'], ()))}
    want |= {r['map'] for r in made if r['how'] == 'lab_machine'}
    want.add('ViridianCity_PokemonCenter_1F')
    row = read('..', 'installer', 'recipes', 'letsgo_rooms', 'papers-are-papers-and-a-computer-to-each-cell.json')
    assert row['areas'] == sorted(want)
    assert row['at'] == '1.4.0'
