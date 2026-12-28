"""THROAT CHOP turns the screen's colours over: the two commands are steps, and a correction that changes another colour
figure stays unread."""
from moves import bd, made


def command(name, **values):
    return {'IsActive': True, 'StartFrame': 28, 'EndFrame': 28, 'group': 0, 'Macro': {'Name': name},
            'Values': [{'Name': k, 'Value': v} for k, v in values.items()]}


def read(*commands):
    real = bd._values
    bd._values = lambda c: {v['Name']: v['Value'] for v in c['Values']}
    try:
        return bd.convert(list(commands), 675)
    finally:
        bd._values = real


PLAIN = dict(brightness=['1.000000'], colorBias=['0.000000'] * 3, colorScale=['1.000000'] * 3, contrast=['1.000000'],
             inversion=['1'], move=['0'], saturation=['1.000000'], sepiaTone=['0.000000'], temperature=['6500.000000'])


def test_the_turning_over_is_two_steps():
    move = read(command('EffColorCorrectionFlg', visible=['1']), command('EffColorCorrectionSet', **PLAIN))
    assert [(s['do'], s.get('visible'), s.get('inversion')) for s in move['steps']] == [('screen_correct_on', 1, None), ('screen_correct', None, 1.0)]
    assert not move.get('unread') and {'screen_correct', 'screen_correct_on'} <= made.PLAYED


def test_a_correction_of_another_figure_stays_unread():
    move = read(command('EffColorCorrectionSet', **dict(PLAIN, saturation=['0.5'])))
    assert not move['steps'] and move['unread']
