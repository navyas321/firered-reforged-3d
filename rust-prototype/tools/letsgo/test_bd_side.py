"""BUG-5e1a7c93: a Brilliant Diamond sequence's group option 1 says whose side a group is for (1 the player's, 2 the foe's). Its parts,
models and cameras were all played at once, from either side (HAMMER ARM drew both its hands in one spot)."""
from moves import bd
from test_move_bd import command


def _groups(options):
    return [dict(GrpNo=n, GroupOption=[dict(Option=0, Value=1), dict(Option=1, Value=v)], Commands=[command(0, 'ParticleCreate', n, file='a/%d.ptcl' % n)])
            for n, v in enumerate(options)]


def test_each_command_keeps_its_group_s_side():
    got = bd.commands_of(_groups((0, 1, 2, 3)) + [dict(GrpNo=9, Commands=[command(0, 'ParticleCreate', 9, file='a/9.ptcl')])])
    assert [(c['group'], c.get('side')) for c in got] == [(0, None), (1, 1), (2, 2), (3, None), (9, None)]


def test_a_part_a_model_and_a_camera_of_a_side_s_group_play_for_that_side_alone():
    commands = [command(0, 'ParticleCreate', 1, file='a/own.ptcl'), command(0, 'ModelCreate', 2, file='a/hand_l'),
                command(0, 'CameraMoveSpecialPos', 3, end=10, posTrg='0', pos='1,2,3', trg='0,0,0'),
                command(0, 'ParticleCreate', 4, file='a/both.ptcl')]
    for c, side in zip(commands, (1, 2, 2, None)):
        if side:
            c['side'] = side
    steps = {(s['do'], s.get('handle'), s.get('file')): s.get('user', 'both') for s in bd.convert(commands, 1)['steps']}
    assert sorted(steps.values(), key=str) == [0, 1, 1, 'both'], steps
    assert steps[('particle', 1, 'own.ptcl')] == 0 and steps[('particle', 4, 'both.ptcl')] == 'both'
