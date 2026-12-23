"""The move form: the made-up example beside FORM.md holds to it, and what does not is named."""
import json
import os

from moves import form

HERE = os.path.dirname(os.path.abspath(__file__))


def example():
    with open(os.path.join(HERE, 'moves', 'example', 'move.json'), encoding='utf-8') as f:
        return json.load(f)


def test_the_example_beside_the_page_holds_to_the_form():
    assert form.check(example()) == []


def test_a_step_of_no_kind_and_a_place_with_no_particle_are_named():
    move = example()
    move['steps'] += [{'at': 85, 'to': 85, 'do': 'sparkle'}, {'at': 86, 'to': 86, 'do': 'particle_place', 'handle': 77}]
    assert form.check(move) == ['step %d: no such kind: sparkle' % (len(move['steps']) - 2),
                                'step %d: particle_place of handle 77, which no particle of this move holds' % (len(move['steps']) - 1)]


def test_every_kind_of_the_table_stands_on_the_page():
    with open(os.path.join(HERE, 'moves', 'FORM.md'), encoding='utf-8') as f:
        page = f.read()
    assert [k.do for k in form.KINDS if '`%s`' % k.do not in page] == []
