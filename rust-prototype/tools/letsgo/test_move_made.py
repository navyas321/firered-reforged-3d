"""The file Setup makes for a move that is played as its game made it (moves/made.py), from a made-up move: nothing is from a game."""
from moves import made


def test_a_made_move_holds_its_steps_and_each_emitter_with_its_picture():
    move = {'steps': [{'at': 0, 'to': 9, 'do': 'particle', 'handle': 1, 'file': 'made.ptcl'}], 'end': 60}
    records = {'made.ptcl': [{'name': 'a', 'size': [5, 5, 5]}, {'name': 'b', 'size': [1, 1, 1]}]}
    manifest = {'made/made.ptcl': {'emitters': [
        {'name': 'a', 'slots': [{'picture': 'p', 'file': 'p', 'across': 4, 'down': 2, 'cells': 8, 'frames': 8}]},
        {'name': 'b', 'slots': []}]}}
    out = made.merge(move, records, manifest)
    assert out['move'] is move
    a, b = out['files']['made.ptcl']
    assert a['picture'] == {'file': 'pictures/p.png', 'across': 4, 'down': 2, 'frames': 8}
    assert 'picture' not in b and b['size'] == [1, 1, 1]


def test_an_emitter_the_manifest_names_otherwise_gets_no_picture():
    out = made.merge({'steps': []}, {'x.ptcl': [{'name': 'a'}]}, {'x/x.ptcl': {'emitters': [
        {'name': 'z', 'slots': [{'picture': 'p', 'file': 'pictures/p.png', 'across': 1, 'down': 1, 'cells': 1, 'frames': 1}]}]}})
    assert out['files']['x.ptcl'] == [{'name': 'a'}]
