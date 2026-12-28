"""ASSURANCE's hands go with a model that is not drawn, and GRASS KNOT's grass is sent to one: both commands are steps of
their own, and a point of the other model in place of its place stays unread."""
from moves import bd, made


def command(name, **values):
    return {'IsActive': True, 'StartFrame': 31, 'EndFrame': 34, 'group': 1, 'Macro': {'Name': name},
            'Values': [{'Name': k, 'Value': v} for k, v in values.items()]}


def read(*commands):
    real = bd._values
    bd._values = lambda c: {v['Name']: v['Value'] for v in c['Values']}
    try:
        return bd.convert(list(commands), 372)
    finally:
        bd._values = real


def test_a_model_that_goes_with_a_model_is_a_step():
    move = read(command('DprModelFollowModel', grpNo=['50'], isPos=['1'], isRot=['1'], isScl=['0'], nodeIndex=['0'],
                        pos=['-0.1', '-0.4', '0.3']),
                command('DprModelFollowModelMove', grpNo=['50'], move=['0'], nodeIndex=['0']))
    assert [(s['do'], s['handle'], s['model']) for s in move['steps']] == [('model_follow_model', 1, 50), ('model_to_model', 1, 50)]
    assert (move['steps'][0]['on_pos'], move['steps'][0]['on_turn'], move['steps'][0]['offset']) == (1, 1, [-0.1, -0.4, 0.3])
    assert not move.get('unread')
    assert {'model_follow_model', 'model_to_model'} <= made.PLAYED


def test_a_point_of_the_other_model_stays_unread():
    move = read(command('DprModelFollowModel', grpNo=['50'], isPos=['1'], nodeIndex=['2']))
    assert not move['steps'] and move['unread']
