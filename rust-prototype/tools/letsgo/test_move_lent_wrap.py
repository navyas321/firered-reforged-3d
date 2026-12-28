"""A picture lent by another particle file is worn as a picture of the emitter's own file is (moves/made.py, `take_lent`):
from made-up records, nothing is from a game."""
from moves import made


def test_a_lent_picture_on_a_sliding_mesh_keeps_its_slots_wrap():
    """MEGAHORN's tube (BUG-5e1a7be8): its streaks lie 2.2 times across and slide, and its picture lies in another file."""
    records = {'made.ptcl': [{'name': 'tube', 'mesh': {}, 'slide': [[-2.2, -0.6, 0.0, -0.1], [1.0, 1.0, 0.0, 0.0]]}]}
    files = {'made.ptcl': [dict(records['made.ptcl'][0])]}
    lent = {'made.ptcl': {(0, 'tube'): {'file': 'pictures/flow.png', 'across': 1, 'down': 1, 'frames': 2}}}
    lies = {'made.ptcl': {(0, 'tube'): {'slot': 0, 'picture': 7, 'file': 'flow', 'wrap': ['repeat', 'repeat'], 'repeat': [1, 1]}}}
    made.take_lent(files, lent, lies, {}, records)
    tube = files['made.ptcl'][0]
    assert tube['picture']['file'] == 'pictures/flow.png'
    assert tube['picture'].get('wrap') == [['repeat', 'repeat']], tube['picture']
    assert tube['slide'] == [[-2.2, -0.6, 0.0, -0.1], [1.0, 1.0, 0.0, 0.0]]


def test_a_lent_picture_on_a_card_is_put_on_it_as_it_is():
    files = {'made.ptcl': [{'name': 'spark'}]}
    picture = {'file': 'pictures/spark.png', 'across': 2, 'down': 2, 'frames': 4}
    made.take_lent(files, {'made.ptcl': {(0, 'spark'): picture}}, {'made.ptcl': {(0, 'spark'): {'slot': 0, 'file': 'spark', 'wrap': ['clamp', 'clamp']}}},
                   {}, {'made.ptcl': [{'name': 'spark'}]})
    assert files['made.ptcl'][0]['picture'] == picture
