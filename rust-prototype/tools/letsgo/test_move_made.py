"""The file Setup makes for a move that is played as its game made it (moves/made.py), from a made-up move: nothing is from a game."""
import pytest
import copy
import json
import math
import os
import re
import struct

import game_data
import lg_particle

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


def test_a_move_whose_row_holds_a_spread_is_made_and_not_held():
    assert 'spread' in made.ASKS, 'a player without it holds the move'
    assert made.not_drawn({'spread': 70.0}) == set()


def test_a_move_holds_the_whole_effect_models_its_steps_name():
    move = {'steps': [{'do': 'model', 'file': 'made.gfbmdl'}, {'do': 'model', 'file': 'lacking.gfbmdl'},
                      {'do': 'model', 'file': 'none.gfbmdl'}, {'do': 'model_place', 'handle': 1}]}
    held = {'made': {'file': 'models/made.glb', 'complete': True}, 'lacking': {'file': 'models/lacking.glb', 'complete': False}}
    assert made.models_of(move, held) == {'made.gfbmdl': 'models/made.glb'}
    assert made.animated_of({'made.gfbmdl': 'models/made.glb'}, held) == []
    held['made']['animation'] = 'made/made.gfbanmcfg'
    assert made.animated_of({'made.gfbmdl': 'models/made.glb'}, held) == ['models/made.glb']


def test_an_emitter_the_manifest_names_otherwise_gets_no_picture():
    out = made.merge({'steps': []}, {'x.ptcl': [{'name': 'a'}]}, {'x/x.ptcl': {'emitters': [
        {'name': 'z', 'slots': [{'picture': 'p', 'file': 'pictures/p.png', 'across': 1, 'down': 1, 'cells': 1, 'frames': 1}]}]}})
    assert out['files']['x.ptcl'] == [{'name': 'a'}]


def test_a_picture_is_made_as_the_game_samples_it_and_a_colour_one_stays_the_shared_one(tmp_path):
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    Image.merge('RGBA', [Image.new('L', (2, 1), v) for v in (200, 90, 0, 255)]).save(tmp_path / 'pictures' / 'two-mm.png')
    two = {'file': 'pictures/two-mm.png', 'across': 1, 'down': 1, 'frames': 1}
    colour = {'file': 'pictures/whole.png', 'across': 1, 'down': 1, 'frames': 1}
    files = {'made.ptcl': [{'name': 'a', 'picture': dict(two)}, {'name': 'b', 'picture': dict(colour)}, {'name': 'c'}]}
    # the header's red, green, blue, alpha: 0 nothing, 1 full, 2 to 5 the stored red, green, blue, alpha
    infos = {'made.ptcl': {'two': {'map': (2, 2, 2, 3), 'fmt': 0x1e01}, 'whole': {'map': (2, 3, 4, 5), 'fmt': 0x2006}}}
    made.lay(files, infos, str(tmp_path))
    a, b, c = files['made.ptcl']
    assert a['picture'] == dict(two, file='made/pictures/two-mm.png', linear=True)
    assert Image.open(tmp_path / 'made' / 'pictures' / 'two-mm.png').getpixel((1, 0)) == (200, 200, 200, 90)
    assert b['picture'] == colour and 'picture' not in c


def test_a_lets_go_emitter_with_two_colours_says_mix_and_its_picture_stored_as_is_is_read_as_stored(tmp_path):
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('bolt', 'coin', 'bolt2'):
        img = Image.new('RGBA', (2, 1), (200, 200, 200, 90))
        img.putpixel((1, 0), (0, 0, 0, 255))
        img.save(tmp_path / 'pictures' / (name + '.png'))

    def of(name):
        return {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1, 'frames': 1}

    white, yellow = [[0, 1, 1, 1]], [[0, 1, 1, 0]]
    files = {'f.ptcl': [{'name': 'a', 'colour': white, 'colour_2': yellow, 'picture': of('bolt')},
                        {'name': 'b', 'colour': white, 'colour_2': yellow, 'picture': of('coin')},
                        {'name': 'c', 'colour': white, 'colour_2': white, 'picture': of('bolt2')},
                        {'name': 'd', 'colour': white, 'picture': of('coin')},
                        {'name': 'e', 'colour': white, 'colour_2': yellow, 'combine': 'add', 'picture': of('coin')}]}
    stored = (2, 3, 4, 5)
    infos = {'f.ptcl': {'bolt': {'map': stored, 'fmt': 0x1c01}, 'coin': {'map': stored, 'fmt': 0x1c06}, 'bolt2': {'map': stored, 'fmt': 0x1c01}}}
    made.lay(files, infos, str(tmp_path))
    a, b, c, d, e = files['f.ptcl']
    assert a.get('combine') == 'mix' and a['picture'] == dict(of('bolt'), file='made/pictures/bolt.png', linear=True), a
    assert Image.open(tmp_path / 'made' / 'pictures' / 'bolt.png').getpixel((0, 0)) == (200, 200, 200, 90)
    assert b.get('combine') == 'mix' and b['picture'] == of('coin')      # sRGB: no copy, no mark
    assert 'combine' not in c and c['picture'] == of('bolt2') and 'combine' not in d and d['picture'] == of('coin')
    assert e['combine'] == 'add'
    # A move mixed already (EMBER's, FLAMETHROWER's and WATER GUN's kind: a two-channel picture) gets the word and nothing else: the
    # same copy under made/pictures with the same mark as without a second colour.
    Image.new('RGBA', (2, 1), (200, 90, 0, 255)).save(tmp_path / 'pictures' / 'two-mm.png')
    old = {'g.ptcl': [{'name': 'a', 'colour': white, 'picture': of('two-mm')}]}
    new = {'g.ptcl': [{'name': 'a', 'colour': white, 'colour_2': yellow, 'picture': of('two-mm')}]}
    for made_of in (old, new):
        made.lay(made_of, {'g.ptcl': {'two': {'map': (2, 2, 2, 3), 'fmt': 0x1e01}}}, str(tmp_path))
    assert new['g.ptcl'][0]['picture'] == old['g.ptcl'][0]['picture'] and new['g.ptcl'][0]['combine'] == 'mix'


def test_a_brilliant_diamond_moves_effect_models_are_written_beside_it_and_one_that_draws_nothing_is_not(tmp_path):
    def command(name, group):
        return {'Macro': {'Name': 'ModelCreate', 'Values': [{'Name': 'file', 'Values': [name]}]},
                'IsActive': True, 'StartFrame': 2, 'EndFrame': 20, 'group': group}

    models = {'made': (b'model', True), 'locator': None}                # 'broken' does not read: the move is made without it
    done = made.make_bd(lambda n: [command('made/made.gfbmdl', 1), command('locator/locator.gfbmdl', 2), command('broken/broken.gfbmdl', 3)],
                        None, str(tmp_path), moves=(1,), model=lambda stem: models[stem])
    assert done == [1]
    held = json.load(open(tmp_path / 'made' / '1.json'))
    assert held['models'] == {'made.gfbmdl': 'made/models/bd-made.glb'} and held['animated'] == ['made/models/bd-made.glb']
    assert (tmp_path / 'made' / 'models' / 'bd-made.glb').read_bytes() == b'model'


def test_a_two_turn_move_of_brilliant_diamond_takes_its_strike_from_the_attack_file(tmp_path):
    """BUG-5e1a7cb4 (DIVE's second turn played the diving in again): Diamond holds such a move as two sequences, `ew<n>` its first
    turn and `ew<n>_attack` its strike, as Let's Go does; the maker read the first alone. A delayed strike (FUTURE SIGHT, DOOM
    DESIRE) is no second turn: its cast stays the move's file."""
    command = {'Macro': {'Name': 'ParticleCreate', 'Values': [{'Name': 'file', 'Values': ['a/made.ptcl']}]},
               'IsActive': True, 'StartFrame': 2, 'EndFrame': 20, 'group': 1}
    names = ['ew291', 'ew291_attack', 'ew340', 'ew340_attack', 'ew353', 'ew353_attack', 'ew248', 'ew248_attack', 'ew264', 'ew264_charge', 'ew005']
    assert made.bd_strikes(names) == {291, 340}
    asked = []

    def sequence(name):
        asked.append(name)
        return [command]

    assert made.make_bd(sequence, lambda stem, images: [], str(tmp_path), moves=(291, 5), strikes={291}) == [291, 5]
    assert asked == ['ew291_attack', 291, 5]
    assert sorted(p.name for p in (tmp_path / 'made').glob('*.json')) == ['291.json', '291_charge.json', '5.json']
    # (one turn alone would play the charge as the hit: neither is kept)
    def lost(name):
        if name == 'ew291_attack':
            raise OSError('no file')
        return [command]

    assert made.make_bd(lost, lambda stem, images: [], str(tmp_path / 'b'), moves=(291,), strikes={291}) == []
    assert not list((tmp_path / 'b').glob('made/*.json'))


def test_setup_reads_the_attack_file_of_a_two_turn_move(monkeypatch):
    held = ['ew291', 'ew291_attack', 'ew2910']

    class Game:
        files = {made.SEQUENCES + '/' + n for n in held}

        def list(self, prefix):
            return sorted(p for p in self.files if p.startswith(prefix))

    monkeypatch.setattr(made, 'listed', lambda game: (291,))
    want = made.needed_bd(Game())
    assert made.SEQUENCES + '/ew291_attack' in want and made.SEQUENCES + '/ew291' in want


def test_setup_reads_what_an_attack_file_names_beyond_the_moves_own(monkeypatch, tmp_path):
    prefabs = 'Data/StreamingAssets/AssetAssistant/Effects/effect/prefab/battle/'
    files = {made.SEQUENCES + '/ew291', made.SEQUENCES + '/ew291_attack', prefabs + 'ef_common_dust'}

    class Game:
        def __init__(self):
            self.files = files

        def list(self, prefix):
            return sorted(p for p in files if p.startswith(prefix))

    def commands(number):
        named = 'a/ef_common_dust.ptcl' if number == 'ew291_attack' else 'a/ew291_own.ptcl'
        return [{'Macro': {'Name': 'ParticleCreate', 'Values': [{'Name': 'file', 'Values': [named]}]},
                 'IsActive': True, 'StartFrame': 2, 'EndFrame': 20, 'group': 1}]

    monkeypatch.setattr(made, 'listed', lambda game: (291,))
    assert made.needed_bd_worn(Game(), str(tmp_path), commands) == [prefabs + 'ef_common_dust']


def test_a_brilliant_diamond_move_is_made_with_each_emitters_picture_and_a_move_that_does_not_read_is_left_out(tmp_path):
    from PIL import Image
    command = {'Macro': {'Name': 'ParticleCreate', 'Values': [{'Name': 'file', 'Values': ['a/made.ptcl']}]},
               'IsActive': True, 'StartFrame': 2, 'EndFrame': 20, 'group': 1}

    def system(stem, images):
        assert stem == 'made'
        images['flame'] = Image.new('RGBA', (4, 2), (1, 2, 3, 4))
        return [{'name': 'a', 'texture': 'flame', 'sheet': [2, 1]}, {'name': 'b'}]

    assert made.make_bd(lambda number: [command], system, str(tmp_path), moves=(5,)) == [5]
    out = json.load(open(tmp_path / 'made' / '5.json'))
    assert out['move']['game'] == 'bdsp'
    a, b = out['files']['made.ptcl']
    assert a == {'name': 'a', 'picture': {'file': 'made/pictures/bd-flame.png', 'across': 2, 'down': 1, 'frames': 2}}
    assert b == {'name': 'b'} and Image.open(tmp_path / 'made' / 'pictures' / 'bd-flame.png').getpixel((0, 0)) == (1, 2, 3, 4)

    def broken(number):
        raise OSError('no such file')

    assert made.make_bd(broken, system, str(tmp_path), moves=(6,)) == []


def test_a_system_brilliant_diamonds_move_names_and_the_game_does_not_hold_shows_nothing(tmp_path):
    def command(name, group):
        return {'Macro': {'Name': 'ParticleCreate', 'Values': [{'Name': 'file', 'Values': [name]}]},
                'IsActive': True, 'StartFrame': 2, 'EndFrame': 20, 'group': group}

    def system(stem, images):
        if stem == 'gone':
            raise FileNotFoundError(stem)
        return [{'name': 'a'}]

    assert made.make_bd(lambda n: [command('a/held.ptcl', 1), command('a/gone.ptcl', 2)], system, str(tmp_path), moves=(5,)) == [5]
    held = json.load(open(tmp_path / 'made' / '5.json'))
    assert held['files'] == {'held.ptcl': [{'name': 'a'}], 'gone.ptcl': []}
    assert made.lacks(held['move'], held['files'], {}) == []
    # A move none of whose effects are in the game keeps our look.
    assert made.make_bd(lambda n: [command('a/gone.ptcl', 1)], system, str(tmp_path), moves=(6,)) == [6]
    bare = json.load(open(tmp_path / 'made' / '6.json'))
    assert made.lacks(bare['move'], bare['files'], {}) == ['none of its effects are in the game']
    assert made.lacks(bare['move'], bare['files'], {'m': 'made/models/bd-m.glb'}) == []


def test_every_move_is_given_to_one_game_or_keeps_ours_and_lets_gos_comes_first():
    numbers = range(1, 11)
    lets_go, diamond = {1, 2, 3, 4}, {3, 4, 5, 6, 7}
    lg_list, bd_list, ours = made.split(numbers, lets_go.__contains__, diamond.__contains__)
    assert (lg_list, bd_list, ours) == ([1, 2, 3, 4], [5, 6, 7], [8, 9, 10])
    assert sorted(lg_list + bd_list + ours) == list(numbers)
    # The test moves stand where the rule puts them.
    assert not set(made.MOVES) & set(made.BD_MOVES)


def test_a_listed_move_with_an_unread_record_is_made_of_what_reads_and_names_the_rest(tmp_path):
    # The rule today: the moves on Setup's list are made with their gaps, to be judged as they are; any other move keeps our look whole.
    command = {'Macro': {'Name': 'SomethingNobodyReads', 'Values': []}, 'IsActive': True, 'StartFrame': 4, 'EndFrame': 9, 'group': 1}
    assert made.make_bd(lambda number: [command], None, str(tmp_path), moves=(5,)) == [5]
    out = json.load(open(tmp_path / 'made' / '5.json'))
    assert out['move']['unread'] == [{'code': 'SomethingNobodyReads', 'count': 1, 'frames': [4]}] and out['move']['steps'] == []
    assert not (tmp_path / 'made' / '6.json').exists()


def test_only_a_whole_move_goes_on_the_widened_list():
    def move(*steps, unread=()):
        return {'steps': [dict(do=do, **more) for do, more in steps], 'unread': [{'code': c, 'count': 1, 'frames': [0]} for c in unread]}

    hit = [('camera_to', {}), ('particle', {'file': 'a'}), ('knock_back', {}), ('motion', {'motion': 16}), ('damage', {}),
           ('sound', {'waves': ['made/sounds/lg-1.wav']})]
    files = {'a': [{'shape': 'cone'}, {'travels': True, 'per_unit': 0.1}]}
    assert made.lacks(move(*hit, unread=['0x78', 'DprCameraGroundCheckFlg']), files, {}) == []        # (the stencil is read now: a step)
    assert made.lacks(move(('turn_to', {}), ('made_step', {}), ('motion', {'motion': 7}), ('model', {'file': 'm'}), unread=['0x37x']), {}, {}) == [
        'a model not made', 'step made_step', 'step motion', 'unread 0x37x']
    assert made.lacks(move(('particle', {'file': 'b'}), ('particle', {'file': 'c'})), {'c': [{'shape': 'mesh'}, {'travels': True}]}, {}) == [
        'a particle system does not read', 'born on a mesh', 'fires as it travels, spacing unknown']
    # A model the game names a locator is a point for particles to go with: nothing of it is drawn, so none has to be made.
    assert made.lacks(move(('model', {'file': 'made_locator.gfbmdl'})), {}, {}) == []
    assert made.lacks(move(('model', {'file': 'made_null_move.gfbmdl'})), {}, {}) == []
    assert made.lacks(move(('model', {'file': 'made_ball.gfbmdl'})), {}, {}) == ['a model not made']
    # A particle that goes with a model passes only when its record's model is known and, where it names a point of the
    # model, that point's place is in the step.
    follow = lambda **more: move(('particle_follow_model', dict(handle=1, **more)))
    assert made.lacks(follow(model=4), {}, {}) == []
    assert made.lacks(follow(), {}, {}) == ["a follower's model is not read"]
    assert made.lacks(follow(model=4, point_of='tip'), {}, {}) == ["a follower's point on its model is not followed"]
    assert made.lacks(follow(model=4, point_of='tip', point=[]), {}, {}) == []
    assert made.lacks(follow(model=-1), {}, {}) == []
    assert made.lacks(move(('particle', {'file': 'd'})), {'d': [{'shape': 'donut', 'tube': 25.0}]}, {}) == []
    # A move's own sound counts only once its wave is made.
    assert made.lacks(move(('sound', {})), {}, {}) == ['a sound not made']
    # The user's clip by an attack's number is its attack clip, where no other step starts that one.
    assert made.lacks(move(('motion', {'who': 0, 'motion': 31})), {}, {}) == []
    assert made.lacks(move(('attack_motion', {'who': 0, 'motion': 31}), ('motion', {'who': 0, 'motion': 31})), {}, {}) == ['step motion']
    # The target asked for a clip by an attack's number plays its own attack (made_move.rs `slot_clip`); another number holds.
    assert made.lacks(move(('motion', {'who': 1, 'motion': 31})), {}, {}) == []
    assert made.lacks(move(('motion', {'who': 1, 'motion': 30}), ('attack_motion', {'who': 0, 'motion': 31})), {}, {}) == []
    assert made.lacks(move(('motion', {'who': 1, 'motion': 17})), {}, {}) == ['step motion']     # (17, the fall: not played; 12 was held here until its name was read)
    assert made.lacks(move(('visible_all', {'visible': 0})), {}, {}) == []
    assert made.lacks(move(('particle_follow_model', {'model': 3, 'on_pos': 1})), {}, {}) == []      # drawn (made_move.rs)
    assert made.lacks(move(('feedback_on', {'visible': 1}), ('feedback', {'weight': 0.5})), {}, {}) == []      # drawn (feedback.rs)
    # A turn to a special spot is played for spot 1 (the other side's middle) and 2 (between the two: the same way from either).
    assert made.lacks(move(('turn_special', {'who': 0, 'spot': 1})), {}, {}) == []
    assert made.lacks(move(('turn_special', {'who': 0, 'spot': 2})), {}, {}) == []
    assert made.lacks(move(('turn_special', {'who': 0, 'spot': 0})), {}, {}) == ['step turn_special']

    # Let's Go has 1 and 2, Brilliant Diamond 2, 3 and 4; 2 has a record nobody reads in Let's Go's, 4 does not read at all.
    def read(number, game):
        if number == 4:
            raise OSError('no such file')
        return move(*hit, unread=['0x99'] if number == 2 else []), files, {}

    assert made.whole_list(range(1, 6), {1, 2}.__contains__, {2, 3, 4}.__contains__, read) == ([1], [3])


def test_a_models_animation_steps_pass_when_they_name_its_own_clip_from_its_start():
    def move(*more):
        steps = [{'do': 'model', 'at': 33, 'to': 50, 'handle': 4, 'file': 'made_hand.gfbmdl'}]
        return {'steps': steps + [dict(at=33, to=50, handle=4, **m) for m in more], 'unread': []}

    models = {'made_hand.gfbmdl': 'made/models/made_hand.glb'}
    own = [{'do': 'model_clip', 'file': 'made_hand.gfbanmcfg'}, {'do': 'model_state', 'state': 'made_hand'}]
    assert made.lacks(move(*own), {}, models) == []
    assert made.lacks(move({'do': 'model_clip', 'index': 0}), {}, models) == []         # Brilliant Diamond's: the first
    for other in ({'do': 'model_clip', 'file': 'made_foot.gfbanmcfg'}, {'do': 'model_clip', 'index': 1},
                  {'do': 'model_state', 'state': 'made_open'}, {'do': 'model_state'}):
        assert made.lacks(move(other), {}, models) == ['step ' + other['do']]
    late = {'steps': move()['steps'] + [{'do': 'model_clip', 'at': 40, 'to': 50, 'handle': 4, 'file': 'made_hand.gfbanmcfg'}], 'unread': []}
    assert made.lacks(late, {}, models) == ['step model_clip']
    stray = {'steps': move()['steps'] + [{'do': 'model_clip', 'at': 33, 'to': 50, 'handle': 9, 'file': 'made_hand.gfbanmcfg'}], 'unread': []}
    assert made.lacks(stray, {}, models) == ['step model_clip']


def test_a_move_s_sheet_shows_its_cells_in_the_order_its_table_gives(tmp_path, monkeypatch):
    """COMET PUNCH's fist: 10 steps over 8 cells, the whole fist held for the first three. Counted one cell a step the fist was
    a thin outline from a third of its life on, and only the burst was seen."""
    table = [0, 0, 0, 1, 2, 3, 4, 5, 6, 7]
    sheet = {'slot': 0, 'file': 'fist', 'across': 4, 'down': 2, 'frames': 10, 'wrap': ['clamp', 'clamp']}
    monkeypatch.setattr(made.lg, 'read', lambda data, number: {'number': number, 'unread': [], 'steps': [
        {'do': 'particle', 'at': 0, 'to': 9, 'handle': 1, 'file': 'f.ptcl'}]})
    monkeypatch.setattr(made.lg_particles, 'read', lambda data, **_: [{'name': 'punch', 'life': 16, 'size': [1.0, 1.0, 1.0]}])
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: {'pictures': {}, 'emitters': [
        {'name': 'punch', 'slots': [{**sheet, 'table': table}]}]})
    monkeypatch.setattr(made, 'give_borrowed', lambda *a, **k: {})
    monkeypatch.setattr(made.points, 'bake', lambda move, waza: None)
    for step in ('lay', 'square_ends', 'open_cards'):
        monkeypatch.setattr(made, step, lambda *a: None)
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    (waza / 'particle' / 'a').mkdir(parents=True)
    (waza / 'sequence' / 'ew004.bseq').write_bytes(b'')
    (waza / 'particle' / 'a' / 'f.ptcl').write_bytes(b'')
    manifest = {'particles': {'a/f.ptcl': {'emitters': [{'name': 'punch', 'slots': [sheet]}]}}, 'models': {}, 'moves': {'4': {}}}
    out = tmp_path / 'out'
    assert made.make(str(waza), str(out), manifest, moves=(4,)) == [4]
    e, = json.loads((out / 'made' / '4.json').read_text())['files']['f.ptcl']
    # the first cell (the middle of the first of eight) for the first three tenths of the life
    assert e['picture']['frames_at'][:2] == [[0.0, 0.0625], [0.299, 0.0625]]


def test_a_moves_parts_go_round_as_their_spin_field_says(tmp_path, monkeypatch):
    """GUST's, EMBER's and FIRE SPIN's parts hold a spin field: it was read for status effects alone, and theirs stood still."""
    asked = []
    monkeypatch.setattr(made.lg, 'read', lambda data, number: {'number': number, 'unread': [], 'steps': [
        {'do': 'particle', 'at': 0, 'to': 9, 'handle': 1, 'file': 'f.ptcl'}]})
    monkeypatch.setattr(made.lg_particles, 'read', lambda data, **how: asked.append(how) or [{'name': 'wind', 'life': 16, 'size': [1.0, 1.0, 1.0]}])
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: {'pictures': {}, 'emitters': [{'name': 'wind', 'slots': []}]})
    monkeypatch.setattr(made, 'give_borrowed', lambda *a, **k: {})
    monkeypatch.setattr(made.points, 'bake', lambda move, waza: None)
    for step in ('lay', 'square_ends', 'open_cards'):
        monkeypatch.setattr(made, step, lambda *a: None)
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    (waza / 'particle' / 'a').mkdir(parents=True)
    (waza / 'sequence' / 'ew016.bseq').write_bytes(b'')
    (waza / 'particle' / 'a' / 'f.ptcl').write_bytes(b'')
    manifest = {'particles': {'a/f.ptcl': {'emitters': [{'name': 'wind', 'slots': []}]}}, 'models': {}, 'moves': {'16': {}}}
    made.make(str(waza), str(tmp_path / 'out'), manifest, moves=(16,))
    assert [how.get('spins') for how in asked] == [True]


def test_a_cards_picture_that_lies_in_another_file_reaches_the_card(tmp_path, monkeypatch):
    """THUNDER's cloud names its second picture, the one that shapes it, from another file: it was never given to the card, which
    then showed its straight edges and was left out."""
    sheet = {'slot': 0, 'file': 'cloud', 'across': 1, 'down': 1, 'frames': 1, 'wrap': ['mirror', 'mirror']}
    away = {**sheet, 'slot': 1, 'file': 'smoke', 'wrap': ['clamp', 'clamp']}
    monkeypatch.setattr(made.lg, 'read', lambda data, number: {'number': number, 'unread': [], 'steps': [
        {'do': 'particle', 'at': 0, 'to': 9, 'handle': 1, 'file': 'f.ptcl'}]})
    # (the reader is asked for the pictures' places too)
    monkeypatch.setattr(made.lg_particles, 'read', lambda data, **_: [{'name': 'cloud', 'life': 16, 'size': [1.0, 1.0, 1.0]}])
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: {'pictures': {}, 'emitters': [{'name': 'cloud', 'slots': [sheet]}]})

    # (the maker also asks for the lent first pictures' own slots: none here)
    def lend(waza, data, out_dir, infos, folder=None, further=None, first=None):
        assert folder is None
        further[(0, 'cloud')] = [away]
        return {}

    monkeypatch.setattr(made, 'give_borrowed', lend)
    monkeypatch.setattr(made.points, 'bake', lambda move, waza: None)
    for step in ('lay', 'square_ends', 'open_cards'):
        monkeypatch.setattr(made, step, lambda *a: None)
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    (waza / 'particle' / 'a').mkdir(parents=True)
    (waza / 'sequence' / 'ew004.bseq').write_bytes(b'')
    (waza / 'particle' / 'a' / 'f.ptcl').write_bytes(b'')
    manifest = {'particles': {'a/f.ptcl': {'emitters': [{'name': 'cloud', 'slots': [sheet]}]}}, 'models': {}, 'moves': {'4': {}}}
    out = tmp_path / 'out'
    assert made.make(str(waza), str(out), manifest, moves=(4,)) == [4]
    e, = json.loads((out / 'made' / '4.json').read_text())['files']['f.ptcl']
    assert e['picture']['shapes'] == ['smoke']


def test_a_pokemons_cry_is_played_and_leaves_nothing_out():
    assert made.lacks({'steps': [{'do': 'cry', 'at': 5, 'to': 5}], 'unread': []}, {}, {}) == []


def test_setups_list_is_the_three_until_the_one_setting_widens_it_to_every_move_the_gate_passes(tmp_path, monkeypatch):
    from test_move_lg import record, timeline
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    whole = timeline(record(30, 30, 10, 0x14, (0, 41)))
    for number, data in ((26, whole), (45, whole), (46, timeline(record(5, 5, 1, 0x7f, (1,))))):     # 0x7f: a record nobody reads
        (waza / 'sequence' / ('ew%03d.bseq' % number)).write_bytes(data)
    manifest = {'particles': {}, 'models': {}, 'moves': {'26': {}, '45': {}, '46': {}}}
    out = tmp_path / 'out'
    (out / 'made').mkdir(parents=True)

    def left(name, game):
        (out / 'made' / name).write_text('{"move":{"game":"%s"}}' % game)

    def held():
        return sorted(p.name for p in (out / 'made').glob('*.json'))

    monkeypatch.setattr(made, 'SETUP_MOVES', 'three')                  # the list of three, still there to fall back to
    left('99.json', 'letsgo')
    left('172.json', 'bdsp')
    assert made.make(str(waza), str(out), manifest) == [26]            # of the three, those there are
    assert held() == ['172.json', '26.json']                           # an older run's file of this game's goes, the other game's stays
    monkeypatch.setattr(made, 'SETUP_MOVES', 'gated')
    left('46.json', 'letsgo')
    assert made.make(str(waza), str(out), manifest) == [26, 45]        # 46 keeps our look: something would be left out
    assert held() == ['172.json', '26.json', '45.json']
    # Moves named by hand are written as they are, and nothing else is touched.
    assert made.make(str(waza), str(out), manifest, moves=(46,)) == [46]
    assert held() == ['172.json', '26.json', '45.json', '46.json']


def test_brilliant_diamonds_list_is_its_own_moves_once_widened(tmp_path, monkeypatch):
    names = ['ew001', 'ew005', 'ew005_turn', 'ew172', 'readme']
    monkeypatch.setattr(made, 'SETUP_MOVES', 'three')                  # the list of three, still there to fall back to
    assert made.bd_numbers(names, lets_go={1}) == made.BD_MOVES
    monkeypatch.setattr(made, 'SETUP_MOVES', 'gated')
    assert made.bd_numbers(names, lets_go={1}) == (5, 172)
    command = {'Macro': {'Name': 'MadeUpCommand', 'Values': []}, 'IsActive': True, 'StartFrame': 2, 'EndFrame': 20, 'group': 1}
    assert made.make_bd(lambda n: [command], None, str(tmp_path), moves=(5,), gated=True) == []
    assert not (tmp_path / 'made' / '5.json').exists()
    assert made.make_bd(lambda n: [command], None, str(tmp_path), moves=(5,)) == [5]


def test_a_move_the_gate_leaves_out_is_named_with_why_in_the_runs_last_lines(tmp_path, capsys, monkeypatch):
    """BUG-5e1a7c4e: four moves were dropped with no word, the run said rc 0 and a player's update took their looks away."""
    real = made.lacks
    monkeypatch.setattr(made, 'lacks', lambda move, *a, **k: {'unread Made', 'a sound not made'} if move['move'] == 5 else set())
    command = {'Macro': {'Name': 'MadeUpCommand', 'Values': []}, 'IsActive': True, 'StartFrame': 2, 'EndFrame': 20, 'group': 1}

    def sequence(number):
        if number == 6:
            raise OSError('no such file')
        return [command]

    assert made.make_bd(sequence, None, str(tmp_path), moves=(416, 5, 236, 6, 311, 675), gated=True) == [416, 236, 311, 675]
    out = capsys.readouterr().out.rstrip().splitlines()
    assert out[-3:] == ['  moves left out and keeping our look: 2', '    move 5: a sound not made; unread Made',
                        '    move 6: OSError no such file']


def test_a_pokemon_let_off_the_ground_is_moved_in_height_and_leaves_nothing_out():
    assert made.lacks({'steps': [{'do': 'float', 'at': 5, 'to': 5, 'who': 0, 'on': 1}], 'unread': []}, {}, {}) == []


def test_the_radial_blur_and_the_backdrops_switch_leave_nothing_out():
    steps = [{'do': 'blur_on', 'at': 1, 'to': 1, 'visible': 1}, {'do': 'blur', 'at': 2, 'to': 4}, {'do': 'background', 'at': 5, 'to': 5, 'visible': 0}]
    assert made.lacks({'steps': steps, 'unread': []}, {}, {}) == []


def test_a_model_asked_for_a_state_it_has_is_whole():
    steps = [{'do': 'model', 'at': 1, 'to': 50, 'handle': 3, 'file': 'x/made.gfbmdl'},
             {'do': 'model_state', 'at': 9, 'to': 9, 'handle': 3, 'state': 'made_open'}]
    move, models = {'steps': steps, 'unread': []}, {'x/made.gfbmdl': 'models/made.glb'}
    assert made.lacks(move, {}, models, {'x/made.gfbmdl': ['Play', 'made_open']}) == []
    assert made.lacks(move, {}, models, {'x/made.gfbmdl': ['Play', 'made_shut']}) == ['step model_state']
    held = {'made': {'file': 'models/made.glb', 'complete': True, 'clips': ['Play', 'made_open']}}
    assert made.states_of(models, held) == {'x/made.gfbmdl': ['Play', 'made_open']}


def test_a_models_light_leaves_nothing_out():
    steps = [{'do': 'model_light', 'at': 5, 'to': 5, 'handle': 3, 'dir': [0.0, -1.0, 0.0]}]
    assert made.lacks({'steps': steps, 'unread': []}, {}, {}) == []


def test_the_particles_tint_leaves_nothing_out():
    assert made.lacks({'steps': [{'do': 'tint_particles', 'at': 1, 'to': 1}], 'unread': []}, {}, {}) == []


def test_a_pokemons_shadow_taken_away_leaves_nothing_out():
    assert made.lacks({'steps': [{'do': 'shadow_visible', 'at': 1, 'to': 1, 'who': 0, 'visible': 0}], 'unread': []}, {}, {}) == []


def test_an_unshaded_effect_models_material_keeps_its_rim_light(tmp_path):
    def material(name, shader='FxMade', switches=None, values=None, **colors):
        return {'name': name, 'shader': shader, 'switches': switches or {}, 'values': values or {}, 'colors': colors}

    rimmed = material('glowing', switches={'FresnelEnable': True}, values={'FresnelPowerCol': 3.0, 'FresnelStrengthCol': 2.0},
                      FresnelColor=(0.5, 1.0, 0.0), Shadow_Color=(1.0, 1.0, 1.0))
    plain = material('plain', switches={'FresnelEnable': False}, FresnelColor=(0.5, 1.0, 0.0))
    inner = material('inner', switches={'FresnelEnable': True}, values={'Def0_OneMin1_FreCol': 1}, FresnelColor=(0.25, 0.0, 0.0))
    shaded = material('shaded', Shadow_Color=(0.5, 0.5, 0.5))           # darkens on its far side: it stays lit
    body = material('body', shader='PokeMade')
    assert made.look_of([rimmed, plain, inner, shaded, body]) == {
        'glowing': {'rim': [1.0, 2.0, 0.0], 'power': 3.0},
        'plain': {'rim': [0.0, 0.0, 0.0], 'power': 1.0},
        'inner': {'rim': [0.25, 0.0, 0.0], 'power': 1.0, 'inner': True}}
    held = {'made': {'file': 'models/made.glb', 'source': 'made/made.gfbmdl'}, 'lit': {'file': 'models/lit.glb', 'source': 'lit/lit.gfbmdl'}}
    read = {'made/made.gfbmdl': [rimmed], 'lit/lit.gfbmdl': [shaded]}
    assert made.looks_of({'made.gfbmdl': 'models/made.glb', 'lit.gfbmdl': 'models/lit.glb'}, held, read.__getitem__) == {
        'models/made.glb': {'glowing': {'rim': [1.0, 2.0, 0.0], 'power': 3.0}}}


def test_a_material_looked_up_by_facing_wears_the_first_constant_as_a_glint_down_its_middle():
    whip = {'name': 'sh_base01', 'shader': 'FxDefault01', 'switches': {'Tex01Enable': True, 'SubColor_Tex1Enable': True},
            'values': {'Tex01_UVW': 1}, 'colors': {'ConstantColor01': (1.0, 1.0, 1.0), 'ConstantColor02': (0.032, 0.032, 0.032),
                                                  'Shadow_Color': (0.294, 0.294, 0.294)}}
    assert made.look_of([whip]) == {'sh_base01': {'rim': [0.968, 0.968, 0.968], 'power': 4.0, 'inner': True}}


def test_a_material_reads_every_table_its_file_switches_on():
    # Iron Tail's tube is looked up by facing and names both tables: the look left before them, so neither was read.
    tube = lit_part(maps=[('LightTableTex', 0), ('HighLightTableTex', 1)], values={'Tex01_UVW': 1},
                    switches={'Tex01Enable': True, 'SubColor_Tex1Enable': True, 'FresnelEnable': False},
                    colors={'ConstantColor01': (1.0, 1.0, 1.0), 'ConstantColor02': (0.032, 0.032, 0.032)})
    look = made.look_of([tube], lambda name: name)['m']
    assert look['rim'] == [0.968, 0.968, 0.968] and look['inner'] is True and look['power'] == 4.0
    assert look['lit']['shade_table'] == 'lt' and look['lit']['glint_table'] == 'ht'
    # A shade table with the highlight switched off shades all the same, and adds no glint.
    shade = lit_part(switches={'HighLightTableEnable': False, 'FresnelEnable': False})
    lit = made.look_of([shade], lambda name: name)['m']['lit']
    assert lit['shade_table'] == 'lt' and lit['glint'] == [0.0, 0.0, 0.0] and lit['shade'] == [0.557, 0.557, 0.557]
    # Nothing darkens by a white shadow colour: no table is asked for.
    white = lit_part(switches={'HighLightTableEnable': False, 'FresnelEnable': False}, colors={'Shadow_Color': (1.0, 1.0, 1.0)})
    assert 'lit' not in made.look_of([white], lambda name: name).get('m', {})


def test_an_effect_models_fading_sheet_keeps_its_alpha_keys_and_draws_over():
    sheet = {'name': 'sh_base02', 'shader': 'FxMulti01', 'switches': {'DepthTest': False}, 'values': {'Alpha_Multiply': 0}, 'colors': {}}
    other = {'name': 'sh_base03', 'shader': 'FxMulti01', 'switches': {}, 'values': {}, 'colors': {}}
    held = {'fol': {'file': 'models/fol.glb', 'source': 'fol/fol.gfbmdl', 'animation': 'anm/fol.gfbanmcfg'}}
    moving = {'fps': 60, 'materials': {'sh_base02': {'Alpha_Multiply': {'kind': 2, 'keys': [[0, 0.06], [7, 1.0], [20, 1.0], [31, 0.0]]}}}}
    out = made.looks_of({'fol.gfbmdl': 'models/fol.glb'}, held, lambda source: [sheet, other], lambda animation: moving)
    assert out['models/fol.glb']['sh_base02'] == {'rim': [0.0, 0.0, 0.0], 'power': 1.0, 'through': True,
                                                 'alpha': [[0.0, 0.06], [0.117, 1.0], [0.333, 1.0], [0.517, 0.0]]}
    assert out['models/fol.glb']['sh_base03'] == {'rim': [0.0, 0.0, 0.0], 'power': 1.0}


def test_a_light_table_is_not_laid_on_a_meshes_picture(tmp_path):
    """PAY DAY's coin names its gold, a light table and a highlight table: multiplied in as pictures, the highlight's black left a coin
    of yellow outlines one saw through."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    Image.new('RGBA', (8, 8), (230, 200, 28, 255)).save(tmp_path / 'pictures' / 'fxpt_coin_m.png')
    for name in ('fxpt_cmn_lt002_m', 'fxpt_coin_hlm_m_lta'):
        Image.new('RGBA', (8, 8), (0, 0, 0, 0)).save(tmp_path / 'pictures' / (name + '.png'))
    words = {'_ColorTexture1BlendType': 0, '_AlphaTexture1BlendType': 0, '_ColorTexture2BlendType': 0, '_AlphaTexture2BlendType': 0}
    further = {1: {'file': 'pictures/fxpt_cmn_lt002_m.png'}, 2: {'file': 'pictures/fxpt_coin_hlm_m_lta.png'}}
    e = {'mesh': {}, 'picture': {'file': 'pictures/fxpt_coin_m.png'}}
    made.bake(e, words, further, {}, str(tmp_path))
    with Image.open(tmp_path / e['picture']['file']) as img:
        assert img.convert('RGBA').getpixel((4, 4)) == (230, 200, 28, 255)


def test_what_a_picture_takes_from_an_added_card_is_kept_below_nothing(tmp_path):
    """PSYCHIC's ring: its program takes the third picture's colour off the first two and adds the second colour after, so what
    goes below nothing comes off that colour. Held at nothing the ring was pale all round."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    Image.new('RGBA', (8, 8), (50, 50, 50, 255)).save(tmp_path / 'pictures' / 'fxpt_ring_m.png')
    Image.new('RGBA', (8, 8), (250, 150, 10, 255)).save(tmp_path / 'pictures' / 'fxpt_color_m.png')
    words = {'_ColorTexture2BlendType': 2, '_AlphaTexture2BlendType': 0}
    further = {2: {'file': 'pictures/fxpt_color_m.png', 'across': 1, 'down': 1}}
    for blend in ('add', 'over'):
        e = {'blend': blend, 'combine': 'add', 'picture': {'file': 'pictures/fxpt_ring_m.png'}}
        made.bake(e, words, further, {}, str(tmp_path))
        with Image.open(tmp_path / e['picture']['file']) as img:
            got = img.convert('RGB').getpixel((4, 4))
        if blend == 'add':
            assert e['signed'] and got == (28, 78, 148)
        else:
            assert 'signed' not in e and got == (0, 0, 40)
    assert 'signed' in made.DRAWN and 'signed' in made.ASKS


def test_a_move_whose_edges_the_real_game_shows_is_drawn_with_them():
    """KARATE CHOP, FLY and REFLECT: frames show a straight-cut end, no cut where one was feared and square tiles."""
    files = {'a.ptcl': [{'open_card': True}, {'trail': {'width': 1.0, 'solid_edge': True}}, {}]}
    made.stand_edges(files)
    assert files == {'a.ptcl': [{}, {'trail': {'width': 1.0}}, {}]}
    assert [made.STAND_INS.get(n) for n in (2, 19, 115)] == [('edges',)] * 3


def test_a_meshes_light_tables_are_put_together_as_its_own_program_reads_them(tmp_path):
    """The stone's program reads its first ramp the emitter's number further on (0.3) and adds the second times the other (0.3)."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    Image.new('RGBA', (8, 8), (200, 200, 200, 255)).save(tmp_path / 'pictures' / 'fxpt_cmn_white001_m.png')
    step, rise = Image.new('RGBA', (256, 8)), Image.new('RGBA', (256, 8))
    for x in range(256):
        for y in range(8):
            step.putpixel((x, y), (253 if x >= 179 else 0,) * 3 + (255,))
            rise.putpixel((x, y), (x, x, x, 255))
    step.save(tmp_path / 'pictures' / 'fxpt_cmn_lt002_m.png')
    rise.save(tmp_path / 'pictures' / 'fxpt_cmn_lt001_m.png')
    words = {'_ColorTexture1BlendType': 0, '_AlphaTexture1BlendType': 0, '_ColorTexture2BlendType': 0, '_AlphaTexture2BlendType': 0}
    further = {1: {'file': 'pictures/fxpt_cmn_lt002_m.png'}, 2: {'file': 'pictures/fxpt_cmn_lt001_m.png'}}
    e = {'mesh': {}, 'lit': [0.3, 0.3], 'picture': {'file': 'pictures/fxpt_cmn_white001_m.png'}}
    made.bake(e, words, further, {}, str(tmp_path))
    assert 'lit' not in e and e['light']['linear'] and e['light']['across'] == e['light']['down'] == e['light']['frames'] == 1
    with Image.open(tmp_path / e['light']['file']) as img:
        ramp = img.convert('RGB')
        assert ramp.size[0] == 256
        # turned away (u 0) the second colour; at u 0.43 the first ramp is already read past its step
        assert ramp.getpixel((0, 0)) == (0, 0, 0) and ramp.getpixel((101, 0))[0] == 0 and ramp.getpixel((104, 0))[0] == 253
        assert ramp.getpixel((255, 0))[:2] == (253, 76)
    assert 'light' in made.DRAWN


def test_a_coins_own_highlight_is_laid_on_its_skin_not_read_as_a_ramp(tmp_path):
    """PAY DAY's third picture is the coin's own highlight (red), laid by the coin's own places and added times 0.6."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    Image.new('RGBA', (8, 8), (230, 200, 28, 255)).save(tmp_path / 'pictures' / 'fxpt_coin_m.png')
    Image.new('RGBA', (256, 8), (253, 253, 253, 255)).save(tmp_path / 'pictures' / 'fxpt_cmn_lt002_m.png')
    Image.new('RGBA', (8, 8), (200, 0, 0, 255)).save(tmp_path / 'pictures' / 'fxpt_coin_hlm_m_lta.png')
    words = {'_ColorTexture1BlendType': 0, '_AlphaTexture1BlendType': 0, '_ColorTexture2BlendType': 0, '_AlphaTexture2BlendType': 0}
    further = {1: {'file': 'pictures/fxpt_cmn_lt002_m.png'}, 2: {'file': 'pictures/fxpt_coin_hlm_m_lta.png'}}
    e = {'mesh': {}, 'lit': [0.9, 0.6], 'picture': {'file': 'pictures/fxpt_coin_m.png'}}
    made.bake(e, words, further, {}, str(tmp_path))
    with Image.open(tmp_path / e['light']['file']) as img:
        assert img.convert('RGB').getpixel((255, 0))[1] == 0
    with Image.open(tmp_path / e['shine']['file']) as img:
        assert img.convert('RGB').getpixel((4, 4)) == (120, 120, 120)
    assert e['shine']['linear'] and 'shine' in made.DRAWN


def test_a_models_own_animation_settings_named_as_it_is_made_leave_nothing_out():
    model = {'do': 'model', 'at': 2, 'to': 9, 'handle': 3, 'file': 'x/made_hand.gfbmdl'}
    settings = lambda at, name: {'do': 'model_config', 'at': at, 'to': at, 'handle': 3, 'file': 'anm/%s.gfbanmcfg' % name}
    left = lambda step: made.lacks({'steps': [model, step], 'unread': []}, {}, {'x/made_hand.gfbmdl': 'models/h.glb'})
    assert left(settings(2, 'made_hand')) == []
    assert left(settings(5, 'made_hand')) == ['step model_config']     # set again later: it may start the motion over
    assert left(settings(2, 'made_other')) == ['step model_config']


def test_a_models_own_motion_started_later_is_what_the_player_does():
    model = {'do': 'model', 'at': 2, 'to': 9, 'handle': 3, 'file': 'x/made_hand.gfbmdl'}
    state = {'do': 'model_state', 'at': 5, 'to': 5, 'handle': 3, 'state': 'made_hand'}
    settings = {'do': 'model_config', 'at': 5, 'to': 5, 'handle': 3, 'file': 'anm/made_hand.gfbanmcfg'}
    left = lambda *steps: made.lacks({'steps': [model, *steps], 'unread': []}, {}, {'x/made_hand.gfbmdl': 'models/h.glb'})
    assert left(state) == [] and left(state, settings) == []
    assert left(dict(state, state='made_other'), settings) == ['step model_config', 'step model_state']


def test_a_state_named_beside_a_one_clip_models_own_motion_is_that_motion():
    """Brilliant Diamond's 480 and 501 (a reading): the model holds one clip, no file holds the state's name, and the move asks for it
    in the frame the model starts, together with the clip by its number or with the model's own settings file."""
    model = {'do': 'model', 'at': 5, 'to': 20, 'handle': 3, 'file': 'x/made_hand.gfbmdl'}
    state = {'do': 'model_state', 'at': 5, 'to': 5, 'handle': 3, 'state': 'made_hand_y'}
    clip = {'do': 'model_clip', 'at': 5, 'to': 5, 'handle': 3, 'index': 0}
    settings = {'do': 'model_config', 'at': 5, 'to': 5, 'handle': 3, 'file': 'anm/made_hand.gfbanmcfg'}
    left = lambda *steps, states=None: made.lacks({'steps': [model, *steps], 'unread': []}, {}, {'x/made_hand.gfbmdl': 'models/h.glb'}, states)
    assert left(clip, state) == [] and left(settings, state) == []
    assert left(state) == ['step model_state']                                     # named alone: nothing says it is the one motion
    assert left(dict(clip, at=9), dict(state, at=9)) == ['step model_clip', 'step model_state']          # later than the start
    assert left(clip, state, states={'x/made_hand.gfbmdl': ['Play', 'made_shut']}) == ['step model_state']      # it holds others
    assert left(dict(settings, file='anm/made_other.gfbanmcfg'), state) == ['step model_config', 'step model_state']


def test_a_late_clip_of_the_models_own_settings_passes_with_a_state_the_model_holds():
    """GUILLOTINE (ew012): the claws are unseen until frame 91 of 60 a second, where the move shows them, asks for the clip of the
    model's own settings file and, in the same frame, for the state that opens them."""
    model = {'do': 'model', 'at': 10, 'to': 90, 'handle': 4, 'file': 'x/made.gfbmdl'}
    clip = {'do': 'model_clip', 'at': 40, 'to': 40, 'handle': 4, 'file': 'made.gfbanmcfg'}
    state = {'do': 'model_state', 'at': 40, 'to': 40, 'handle': 4, 'state': 'made_open'}
    held = {'x/made.gfbmdl': ['made_close', 'made_open']}
    left = lambda states, *steps: made.lacks({'steps': [model, *steps], 'unread': []}, {}, {'x/made.gfbmdl': 'models/made.glb'}, states)
    assert left(held, clip, state) == []
    assert left({}, clip, state) == ['step model_clip', 'step model_state']
    assert left(held, clip, dict(state, at=41, to=41)) == ['step model_clip']
    assert left(held, dict(clip, file='made_foot.gfbanmcfg'), state) == ['step model_clip']


def test_a_camera_file_move_is_whole_under_its_switch(monkeypatch):
    """TELEPORT and SELF-DESTRUCT name a camera file; the three records beside it show nothing we draw (a reading)."""
    steps = [{'do': 'camera_reset', 'at': 0, 'to': 0}, {'do': 'camera_file', 'at': 0, 'to': 0, 'file': 'made/made.gfbcam'},
             {'do': 'camera_reset', 'at': 180, 'to': 180}]
    move = {'steps': steps, 'unread': [{'code': c} for c in ('0x31', '0x33', '0x34')]}
    on = tuple(k for k in made.lg_particles.ON if k != 'camera_file')
    monkeypatch.setattr(made.lg_particles, 'ON', on + ('camera_file',))
    assert made.lacks(move, {}, {}) == []
    monkeypatch.setattr(made.lg_particles, 'ON', on)
    assert made.lacks(move, {}, {}) == ['step camera_file', 'unread 0x31', 'unread 0x33', 'unread 0x34']


def test_a_made_move_with_a_camera_file_carries_its_view(tmp_path, monkeypatch):
    from moves import events
    import import_letsgo_trade
    monkeypatch.setattr(made.lg, 'read', lambda data, number: {'number': number, 'unread': [], 'steps': [
        {'do': 'camera_file', 'at': 0, 'to': 0, 'file': 'made/made.gfbcam'}]})
    monkeypatch.setattr(events, 'view', lambda stem, data, waza, camera: {'name': stem, 'position': [[0, 0, 0]], 'camera': camera})
    monkeypatch.setattr(import_letsgo_trade, 'camera', 'the reader')
    monkeypatch.setattr(made.points, 'bake', lambda move, waza: None)
    for step in ('lay', 'square_ends', 'open_cards', 'apart'):
        monkeypatch.setattr(made, step, lambda *a, **k: None)
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    (waza / 'sequence' / 'ew100.bseq').write_bytes(b'')
    out = tmp_path / 'out'
    stubbed = events.view
    monkeypatch.setattr(events, 'view', lambda *a: {k: v for k, v in stubbed(*a).items() if k != 'camera'} | {'by': a[3]})
    assert made.make(str(waza), str(out), {'particles': {}, 'models': {}, 'moves': {'100': {}}}, moves=(100,)) == [100]
    assert json.loads((out / 'made' / '100.json').read_text())['view'] == {'name': 'ew100', 'position': [[0, 0, 0]], 'by': 'the reader'}


def test_a_picture_that_lies_in_another_particle_file_is_given_to_its_emitter():
    slot = lambda k, name: {'slot': k, 'picture': name, 'across': 2, 'down': 1, 'frames': 2}
    own = {'emitters': [{'name': 'all here', 'slots': [slot(0, 'a')]},
                        {'name': 'first elsewhere', 'slots': [slot(1, 'b')], 'unnamed': [(0, 7)]},
                        {'name': 'held nowhere', 'slots': [], 'unnamed': [(0, 9)]}]}
    again = {'emitters': [own['emitters'][0], {'name': 'first elsewhere', 'slots': [slot(0, 'far'), slot(1, 'b')]}, own['emitters'][2]]}
    assert made.borrowed(own, again, lambda s: s['picture'] + '-stem') == {
        (1, 'first elsewhere'): {'file': 'pictures/far-stem.png', 'across': 2, 'down': 1, 'frames': 2}}


def test_a_slot_whose_picture_the_file_does_not_name_is_said():
    block = bytearray(0xac0)
    struct.pack_into('<Q', block, lg_particle.SLOT_ID, 7)
    struct.pack_into('<Q', block, lg_particle.SLOT_ID + lg_particle.SLOT_ID_STEP, 8)
    assert lg_particle.unnamed(bytes(block), {8: 'here'}) == [(0, 7)]


def test_an_emitter_with_an_unread_colour_or_drawing_holds_its_move():
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a.ptcl', 'at': 0}]}
    held = lambda e: made.lacks(move, {'a.ptcl': [e]}, {})
    assert held({'unread': ['colour state']}) == ["an emitter's colour state is not read"]
    assert held({'draw': 'ribbon'}) == ['an emitter drawn ribbon is not drawn']
    assert held({'combine': 'add', 'picture': {'quarter': True}, 'orbit': [0.1, 0, 0]}) == []
    assert held({'picture': {'play': 'sideways'}}) == ['a sheet sideways is not played']
    assert held({'unread': ['noise'], 'combine': 'mix', 'draw': 'mesh'}) == []


def test_a_child_emitter_holds_its_move_where_the_player_does_not_play_it(monkeypatch):
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a.ptcl', 'at': 0}]}
    monkeypatch.setattr(made, 'PLAYS_CHILDREN', False, raising=False)
    assert made.lacks(move, {'a.ptcl': [{}, {'born_of': {'emitter': 0}}]}, {}) == ['a child emitter is not played']
    monkeypatch.setattr(made, 'PLAYS_CHILDREN', True, raising=False)
    assert made.lacks(move, {'a.ptcl': [{}, {'born_of': {'emitter': 0}}]}, {}) == []


def test_a_trail_the_player_draws_holds_no_move():
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a.ptcl', 'at': 0}]}
    assert made.lacks(move, {'a.ptcl': [{'trail': {'life': 0.5}}]}, {}) == []


def test_a_lets_go_trail_part_holds_its_move_until_its_form_is_settled(monkeypatch):
    # Settled since the length was read as the float it is (the game's own emitter names say trail); the hold is shown with the switch off.
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a.ptcl', 'at': 0}]}
    of = {'a.ptcl': [{'trail': {'life': 0.5}, 'trail_part': 'EP02'}]}
    assert made.lacks(move, of, {}) == [], 'as shipped it plays'
    monkeypatch.setattr(made, 'TRAIL_PARTS_SETTLED', False)
    assert made.lacks(move, of, {}) == ["a trail's length and width are not settled"]


def test_an_emitter_with_a_keyword_the_reader_does_not_know_holds_its_move():
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a.ptcl', 'at': 0}]}
    held = lambda *names: made.lacks(move, {'a.ptcl': [{'unread': list(names)}]}, {})
    assert held('combiner ice01') == ["an emitter's combiner ice01 is not read"]
    assert held('keyword stripeenabled_on') == ["an emitter's keyword stripeenabled_on is not read"]
    assert held('combiner motion', 'soft particle') == [], 'only said, as before'


def test_an_emitter_with_a_combiner_that_has_no_drawing_holds_its_move():
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a.ptcl', 'at': 0}]}
    e = {'combiner': 'dissolve_tex01_col_multi', 'unread': ['combiner dissolve_tex01_col_multi'], 'alpha_gain': True}
    assert made.lacks(move, {'a.ptcl': [e]}, {}) == ["an emitter's combiner dissolve_tex01_col_multi is not read"]


def test_a_cut_alpha_holds_no_move():
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a.ptcl', 'at': 0}]}
    assert made.lacks(move, {'a.ptcl': [{'alpha_cut': True}]}, {}) == []


def test_setup_makes_every_move_the_gate_passes():
    """A move plays as its own game made it, with that game's sounds, only where Setup made it: every move with nothing left out."""
    assert made.SETUP_MOVES == 'gated'


def test_as_shipped_a_passing_move_is_made_and_a_held_one_keeps_our_look(tmp_path):
    """The switch as Setup has it: 45 has nothing left out and is made; 46 has a record nobody reads, so no file is written for it and the
    player plays our look."""
    from test_move_lg import record, timeline
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    for number, data in ((45, timeline(record(30, 30, 10, 0x14, (0, 41)))), (46, timeline(record(5, 5, 1, 0x7f, (1,))))):
        (waza / 'sequence' / ('ew%03d.bseq' % number)).write_bytes(data)
    out = tmp_path / 'out'
    assert made.make(str(waza), str(out), {'particles': {}, 'models': {}, 'moves': {'45': {}, '46': {}}}) == [45]
    assert sorted(p.name for p in (out / 'made').glob('*.json')) == ['45.json']


def test_a_move_held_by_name_keeps_our_look_though_the_gate_passes_it(tmp_path, monkeypatch):
    """The hold by name, which SKY ATTACK stood under until its tail card wore its mask."""
    from test_move_lg import record, timeline
    assert made.HELD == () and made.AWAITS_A_FRAME == ()
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    (waza / 'sequence' / 'ew045.bseq').write_bytes(timeline(record(30, 30, 10, 0x14, (0, 41))))
    monkeypatch.setattr(made, 'HELD', (45,))
    out = tmp_path / 'out'
    assert made.make(str(waza), str(out), {'particles': {}, 'models': {}, 'moves': {'45': {}}}) == []
    assert not list(out.glob('made/*.json'))


def test_a_move_neither_game_plays_is_written_as_the_like_moves_file(tmp_path):
    """RETURN (216) has no effect in either game: Setup writes it as BODY SLAM (34), look and sounds, and keeps it from the pruning."""
    from test_move_lg import record, timeline
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    (waza / 'sequence' / 'ew034.bseq').write_bytes(timeline(record(30, 30, 10, 0x14, (0, 41))))
    out = tmp_path / 'out'
    assert made.make(str(waza), str(out), {'particles': {}, 'models': {}, 'moves': {'34': {}}}) == [34, 216]
    assert (out / 'made' / '216.json').read_bytes() == (out / 'made' / '34.json').read_bytes()


def test_a_move_whose_like_move_is_not_made_keeps_our_look(tmp_path):
    (tmp_path / 'made').mkdir()
    assert made.lend_moves(str(tmp_path), [1, 2]) == [] and not list((tmp_path / 'made').iterdir())


def test_brilliant_diamond_does_not_make_a_borrowed_move(tmp_path, monkeypatch):
    (tmp_path / 'effects.json').write_text(json.dumps({'moves': {}}), encoding='utf-8')
    folder = tmp_path.joinpath('romfs', *made.SEQUENCES.split('/'))
    folder.mkdir(parents=True)
    for name in ('ew172', 'ew216'):
        (folder / name).write_bytes(b'')
    asked = []
    monkeypatch.setattr(made, 'make_bd', lambda sequence, system, out, moves, **kw: asked.extend(moves) or [])
    monkeypatch.setattr(made, 'SETUP_MOVES', 'gated')
    made.make_bd_from(str(tmp_path / 'romfs'), str(tmp_path))
    assert asked == [172]


def test_setup_has_a_row_for_each_games_moves():
    """Setup makes a finished install's moves again only where a row says the stage changed."""
    recipes = os.path.join(os.path.dirname(__file__), '..', '..', '..', 'installer', 'recipes')
    for group, row, areas in (('letsgo_effects', 'moves-all-gated', 'all'), ('bdsp_pokemon', 'moves-all-gated-bd', ['moves'])):
        with open(os.path.join(recipes, group, row + '.json'), encoding='utf-8') as f:
            r = json.load(f)
        assert (r['id'], r['areas'], r['at']) == (row, areas, '2.0.0')
    with open(os.path.join(recipes, 'letsgo_effects', 'moves-neither-game-plays.json'), encoding='utf-8') as f:
        r = json.load(f)
    assert (r['id'], r['areas'], r['at']) == ('moves-neither-game-plays', 'all', '2.2.0')


def test_a_picture_that_tiles_is_shaped_by_the_clamped_one_laid_over_it(tmp_path):
    from PIL import Image
    slot = lambda n, stem, wrap: {'slot': n, 'picture': stem, 'file': stem, 'across': 1, 'down': 1, 'frames': 1, 'wrap': [wrap, wrap]}
    records = {'made.ptcl': [{'name': 'cloud'}, {'name': 'own shape'}]}
    manifest = {'made/made.ptcl': {'emitters': [{'name': 'cloud', 'slots': [slot(0, 'noise', 'repeat'), slot(1, 'round', 'clamp')]},
                                                {'name': 'own shape', 'slots': [slot(0, 'puff', 'clamp'), slot(1, 'round', 'clamp')]}]}}
    files = made.merge({'steps': []}, records, manifest)['files']
    os.makedirs(tmp_path / 'pictures')
    Image.new('RGBA', (2, 1), (200, 100, 50, 255)).save(tmp_path / 'pictures' / 'noise.png')
    Image.new('RGBA', (2, 1), (9, 9, 9, 255)).save(tmp_path / 'pictures' / 'puff.png')
    round_ = Image.new('RGBA', (2, 1), (255, 255, 255, 255))
    round_.putpixel((0, 0), (255, 255, 255, 0))
    round_.save(tmp_path / 'pictures' / 'round.png')
    made.lay(files, {}, str(tmp_path))
    cloud, own = (e['picture'] for e in files['made.ptcl'])
    assert own['file'] == 'pictures/puff.png' and 'mask' not in own
    assert cloud['file'] == 'made/pictures/noise-by-round.png' and 'mask' not in cloud
    out = Image.open(tmp_path / cloud['file'])
    assert [out.getpixel((x, 0)) for x in (0, 1)] == [(200, 100, 50, 0), (200, 100, 50, 255)]


def test_a_brilliant_diamond_trail_is_drawn_whole(tmp_path):
    """The game lays a trail's picture along its whole strip, one width: a square end seen there is the game's own, unless something
    of the picture is left unapplied."""
    from PIL import Image
    (tmp_path / 'made' / 'pictures').mkdir(parents=True)
    Image.new('RGBA', (4, 4), (255, 255, 255, 255)).save(tmp_path / 'made' / 'pictures' / 'full.png')
    whole, left = ({'picture': {'file': 'made/pictures/full.png'}, 'trail': {'alpha': [[0.0, 1.0]]}} for _ in range(2))
    left['unapplied'] = True
    made.square_ends({'a': [whole, left]}, str(tmp_path), unity=True)
    assert 'solid_edge' not in whole['trail'] and left['trail'].get('solid_edge')


def test_a_trail_on_a_picture_solid_to_its_edge_holds_its_move(tmp_path):
    """The player lays a trail's picture along the whole strip and cuts nothing: a picture that still shows at its border ends the streak
    in a square cut (seen: Karate Chop, a yellow bar). A picture that fades out before its border does not."""
    from PIL import Image
    (tmp_path / 'made' / 'pictures').mkdir(parents=True)
    faded = Image.new('RGBA', (4, 4), (0, 0, 0, 0))
    faded.putpixel((1, 1), (255, 255, 255, 255))
    solid = faded.copy()
    for y in range(4):
        solid.putpixel((3, y), (255, 255, 255, 255))
    faded.save(tmp_path / 'made' / 'pictures' / 'faded.png')
    solid.save(tmp_path / 'made' / 'pictures' / 'solid.png')

    def of(name, blend):
        return {'a.ptcl': [{'trail': {'life': 0.5}, 'blend': blend, 'picture': {'file': 'made/pictures/%s.png' % name}}]}

    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a.ptcl'}]}
    for blend in ('add', 'over'):
        files = of('solid', blend)
        made.square_ends(files, str(tmp_path))
        assert made.lacks(move, files, {}) == ['a trail on a picture solid to its edge'], blend
        files = of('faded', blend)
        made.square_ends(files, str(tmp_path))
        assert made.lacks(move, files, {}) == [], blend


def test_setup_makes_no_move_the_game_does_not_have(monkeypatch):
    """A move's files and sounds are made only for a number the game has: FireRed's 1 to 354 and the moves Modern adds above them
    (data/modern.json; effects-moves.json lists both). (This test first held 354 as the last move, which was wrong: 355 is Modern's.)"""
    monkeypatch.setattr(made, 'SETUP_MOVES', 'gated')
    with open(game_data.data_file('modern.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')), encoding='utf-8') as f:
        added = {row['num'] for row in json.load(f)['added_moves'].values()}
    assert made.GAMES_MOVES == set(range(1, 355)) | added
    assert made.bd_numbers(['ew000', 'ew354', 'ew355', 'ew357', 'ew999'], lets_go=set()) == (354, 355)
    assert made.of_the_game([0, 1, 354, 355, 357, 999]) == [1, 354, 355]


def test_a_sound_no_made_move_plays_is_taken_away(tmp_path):
    """A held move's waves are written while it is read; only the made moves' stay, and another game's are left alone."""
    sounds = tmp_path / 'made' / 'sounds'
    sounds.mkdir(parents=True)
    for name in ('lg-1.wav', 'lg-2.wav', 'bd-3.wav'):
        (sounds / name).write_bytes(b'x')
    for number, wave in ((1, 'made/sounds/lg-1.wav'), (2, 'made/sounds/lg-2.wav')):
        step = {'do': 'sound', 'waves': [wave]}
        (tmp_path / 'made' / ('%d.json' % number)).write_text(json.dumps({'move': {'game': 'letsgo', 'steps': [step]}}), encoding='utf-8')
    made.prune(str(tmp_path), 'letsgo', {1})
    assert sorted(p.name for p in sounds.iterdir()) == ['bd-3.wav', 'lg-1.wav']


def test_a_move_held_after_it_was_made_leaves_no_made_file_naming_a_sound_that_is_gone(tmp_path):
    """The game reads the made files that are there and no list of moves: a move made before and held now has none, so it plays our look
    with no file asked for. A wave a kept move shares with the held one stays."""
    sounds = tmp_path / 'made' / 'sounds'
    sounds.mkdir(parents=True)
    for name in ('lg-shared.wav', 'lg-held.wav'):
        (sounds / name).write_bytes(b'x')
    for number, waves in ((1, ['lg-shared.wav']), (2, ['lg-shared.wav', 'lg-held.wav'])):
        step = {'do': 'sound', 'waves': ['made/sounds/' + w for w in waves]}
        (tmp_path / 'made' / ('%d.json' % number)).write_text(json.dumps({'move': {'game': 'letsgo', 'steps': [step]}}), encoding='utf-8')
    made.prune(str(tmp_path), 'letsgo', {1})
    assert not (tmp_path / 'made' / '2.json').exists()
    named = [w for p in (tmp_path / 'made').glob('*.json') for s in json.loads(p.read_text(encoding='utf-8'))['move']['steps'] for w in s['waves']]
    assert named == ['made/sounds/lg-shared.wav'] and all((tmp_path / w).is_file() for w in named)
    assert not (sounds / 'lg-held.wav').exists()


def test_a_card_whose_picture_still_shows_at_its_border_holds_its_move(tmp_path):
    """Seen at full size on five of ten moves (numbers 92, 93, 94, 167, 354): the flat card a particle is painted on showed its
    straight edges. A picture that is not clear at the border of its cell says the shape is another picture's, not read."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    def save(name, alpha, rgb=255, size=(8, 8), inner=255):
        img = Image.new('RGBA', size, (rgb, rgb, rgb, alpha))
        img.paste((255, 255, 255, inner), (2, 2, size[0] - 2, size[1] - 2))
        img.save(tmp_path / 'pictures' / name)
        return {'file': 'pictures/' + name, 'across': 1, 'down': 1}
    pale, clear, black = save('pale.png', 60), save('clear.png', 0), save('black.png', 255, rgb=0)
    cells = save('cells.png', 0, size=(16, 8))
    cells['across'] = 2                                                             # the first paste spans the cells' border
    cut = save('cut.png', 60)
    emitters = [{'picture': pale}, {'picture': clear}, {'picture': black, 'blend': 'add'}, {'picture': black}, {'picture': cells},
                {'picture': pale, 'mesh': {}}, {'picture': pale, 'trail': {}}, {'picture': cut, 'alpha_cut': True, 'alpha': [[0.0, 0.5]]}]
    made.open_cards({'a': emitters}, str(tmp_path))
    assert [bool(e.get('open_card')) for e in emitters] == [True, False, False, True, True, False, False, False]
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'a'}]}
    assert 'a card open at its edge' in made.lacks(move, {'a': emitters[:1]}, {})
    assert 'a card open at its edge' not in made.lacks(move, {'a': emitters[1:3]}, {})


def test_a_camera_files_solid_card_is_a_tint_over_the_whole_view(tmp_path):
    """LEER's two dark cards: a solid picture a camera file lays before the lens covers the view, so no edge of it is seen."""
    from PIL import Image
    (tmp_path / 'pictures').mkdir()
    Image.new('RGBA', (8, 8), (255, 255, 255, 255)).save(tmp_path / 'pictures' / 'solid.png')
    Image.new('RGBA', (8, 8), (255, 255, 255, 120)).save(tmp_path / 'pictures' / 'half.png')
    solid, half = {'file': 'pictures/solid.png'}, {'file': 'pictures/half.png'}
    files = {'ew000_cam.ptcl': [{'picture': solid}, {'picture': half}], 'ew000_hit.ptcl': [{'picture': solid}]}
    made.open_cards(files, str(tmp_path))
    assert [bool(e.get('open_card')) for es in files.values() for e in es] == [False, True, True]


def test_a_mesh_that_slides_wears_its_two_pictures_each_as_it_lies(tmp_path):
    from PIL import Image
    slot = lambda n, stem, wrap, repeat: {'slot': n, 'picture': stem, 'file': stem, 'across': 1, 'down': 1, 'frames': 1,
                                          'wrap': wrap, 'repeat': repeat}
    manifest = {'f': {'emitters': [{'name': 'a', 'slots': [slot(0, 'grain', ['repeat', 'repeat'], [1, 1]),
                                                           slot(1, 'shape', ['mirror', 'clamp'], [2, 1])]}]}}
    record = {'name': 'a', 'mesh': {}, 'slide': [[1.0, 3.0, 0.0, 0.0], [2.0, 1.0, -0.005, -0.025]]}
    e, = made.merge({'steps': []}, {'f': [record]}, manifest)['files']['f']
    # the slot's own "twice across" lays the second picture twice as often; the record read from the file is left as it was
    assert e['slide'] == [[1.0, 3.0, 0.0, 0.0], [4.0, 1.0, -0.005, -0.025]] and record['slide'][1][0] == 2.0
    assert e['picture']['second'] == {'file': 'pictures/shape.png', 'across': 1, 'down': 1, 'frames': 1}
    assert e['picture']['wrap'] == [['repeat', 'repeat'], ['mirror', 'clamp']] and 'mask' not in e['picture']
    # the second picture is sampled as the game samples it too
    os.makedirs(tmp_path / 'pictures')
    for stem in ('grain', 'shape'):
        Image.new('RGBA', (2, 1), (200, 100, 50, 255)).save(tmp_path / 'pictures' / (stem + '.png'))
    made.lay({'f': [e]}, {'f': {'shape': {'map': (2, 2, 2, 2), 'fmt': 6}}}, str(tmp_path))
    assert e['picture']['second']['file'] == 'made/pictures/shape.png'
    assert e['picture']['file'] == 'pictures/grain.png'


def test_a_sliding_mesh_of_any_blend_holds_no_move():
    # The player lays a sliding mesh with every blend a file asks (made_material).
    move = {'steps': [{'do': 'particle', 'file': 'f'}], 'unread': []}
    mesh = {'mesh': {}, 'slide': [[1.0, 1.0, 0.0, 0.01]] * 2}
    for blend in ('over', 'add', 'screen', 'subtract', 'multiply'):
        assert made.lacks(move, {'f': [dict(mesh, blend=blend)]}, {}) == []


def test_a_screened_card_shows_nothing_where_its_picture_is_black(tmp_path):
    """The player draws a screen blend as an added one, so black adds nothing: a glow that fades to black is no card with edges."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    img = Image.new('RGBA', (8, 8), (0, 0, 0, 255))
    img.paste((255, 255, 255, 255), (2, 2, 6, 6))
    img.save(tmp_path / 'pictures' / 'p.png')
    emitters = [{'picture': {'file': 'pictures/p.png'}, 'blend': 'screen'}]
    made.open_cards({'a': emitters}, str(tmp_path))
    assert not emitters[0].get('open_card')


def test_a_mesh_worn_with_a_sheet_that_tiles_holds_its_move():
    """Seen as grey sheets up to the sky and a faceted dome (numbers 93, 94): the mesh's first picture repeats both ways, so what
    shapes and fades it is in the further pictures. Changed: the player now wears the second one over it, so such a mesh is held
    only where that one is not there to wear."""
    wraps = lambda *ws: [{'slot': i, 'file': 'p%d' % i, 'wrap': [w, w]} for i, w in enumerate(ws)]
    manifest = {'f': {'emitters': [{'name': 'a', 'slots': wraps('repeat', 'repeat')}, {'name': 'b', 'slots': wraps('clamp', 'repeat')},
                                   {'name': 'c', 'slots': wraps('repeat')}]}}
    files = made.merge({}, {'f': [{'name': 'a', 'mesh': {}}, {'name': 'b', 'mesh': {}}, {'name': 'c', 'mesh': {}}]}, manifest)['files']['f']
    assert [bool(e['picture'].get('tiles')) for e in files] == [True, False, False]
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'f'}]}
    assert 'a mesh whose picture tiles' not in made.lacks(move, {'f': files[:1]}, {})
    bare = dict(files[0], picture={k: v for k, v in files[0]['picture'].items() if k != 'second'})
    assert 'a mesh whose picture tiles' in made.lacks(move, {'f': [bare]}, {})
    assert 'a mesh whose picture tiles' not in made.lacks(move, {'f': files[1:]}, {})
    assert 'a mesh whose picture tiles' not in made.lacks(move, {'f': [{'picture': {'file': 'x', 'tiles': True}}]}, {})


def test_a_streak_stretched_along_its_way_is_not_an_open_card(tmp_path):
    """Number 175 was seen right at full size with a stretched streak whose picture runs to the ends of its cell: a streak's ends are
    its own shape."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    Image.new('RGBA', (8, 8), (255, 255, 255, 200)).save(tmp_path / 'pictures' / 'p.png')
    picture = {'file': 'pictures/p.png', 'across': 1, 'down': 1}
    emitters = [{'picture': picture, 'draw': 'stretched'}, {'picture': picture}]
    made.open_cards({'a': emitters}, str(tmp_path))
    assert [bool(e.get('open_card')) for e in emitters] == [False, True]


def test_a_black_part_with_no_picture_holds_its_move():
    # Sharpen (159): its highlight's part names a black colour and no picture and no edge light; drawn, it is a solid black block.
    def part(colour, **switches):
        return {'name': 'm', 'shader': 'FxMulti01', 'colors': {'ConstantColor01': colour}, 'switches': switches, 'values': {}}
    held = {'glint': {'source': 'glint/glint.gfbmdl'}}
    models = {'glint.gfbmdl': 'models/glint.glb'}
    black = lambda materials: made.black_part(models, held, lambda source: materials)
    assert black([part((0.0, 0.0, 0.0))])
    assert not black([part((1.0, 1.0, 1.0))])
    assert not black([part((0.0, 0.0, 0.0), Tex01Enable=True)])
    assert not black([part((0.0, 0.0, 0.0), FresnelEnable=True)])
    move = {'unread': [], 'steps': []}
    assert made.lacks(move, {}, {}, black=True) == ['a black part with no picture']
    assert made.lacks(move, {}, {}) == []


def test_a_part_drawn_by_its_own_program_is_no_black_part():
    # SHARPEN's shell (BUG-a8ff6408): a black colour at rest that its animation raises to white, added by its own program.
    shell = {'name': 'Highlight_MT', 'shader': 'FxMulti01', 'colors': {'ConstantColor01': (0.0, 0.0, 0.0)}, 'switches': {}, 'values': {}, 'maps': [('Tex01WRAP', 0)]}
    held = {'glint': {'source': 'glint/glint.gfbmdl'}}
    models = {'glint.gfbmdl': 'models/glint.glb'}
    drawn = {'models/glint.glb': {'Highlight_MT': {'program': {'shader': 's'}}}}
    assert not made.black_part(models, held, lambda source: [shell], drawn)
    assert made.black_part(models, held, lambda source: [shell])
    assert 159 not in made.STAND_INS


def test_the_users_run_holds_no_move():
    # motion 8, read as the run: the player plays it for the user; asked of the target it is still not played
    move = lambda who: {'unread': [], 'steps': [{'do': 'motion', 'at': 0, 'who': who, 'motion': 8}]}
    assert made.lacks(move(0), {}, {}) == []
    assert made.lacks(move(1), {}, {}) == ['step motion']


def test_a_move_with_stand_ins_is_drawn_without_its_unread_parts():
    # D-1683, the owner's "Draw": SHARPEN's cube and glints come from the game's file. Its black highlight part (no picture, no edge
    # light) is left out, its steps with it, and its cube is drawn without the highlight table no reader reads.
    move = {'unread': [], 'steps': [{'do': 'model', 'at': 0, 'handle': 1, 'file': 'a.gfbmdl'}, {'do': 'model', 'at': 0, 'handle': 2, 'file': 'glint.gfbmdl'},
                                    {'do': 'model_scale', 'at': 1, 'handle': 2}, {'do': 'model_scale', 'at': 1, 'handle': 1},
                                    {'do': 'particle', 'at': 0, 'handle': 2, 'file': 'p.ptcl'}]}
    models = {'a.gfbmdl': 'models/a.glb', 'glint.gfbmdl': 'models/glint.glb'}
    made.leave_out(move, models, ['glint.gfbmdl'])
    assert models == {'a.gfbmdl': 'models/a.glb'}
    assert [(s['do'], s['handle']) for s in move['steps']] == [('model', 1), ('model_scale', 1), ('particle', 2)]
    assert 159 not in made.STAND_INS    # its shell is drawn by its own program now
    assert made.STAND_INS[57] == ('0x3b', '0x77') and made.STAND_INS[153] == ('edges',), 'SURF and EXPLOSION go in as readings'
    assert made.lacks(move, {'p.ptcl': []}, models) == []


def test_setup_holds_a_black_part_no_program_draws_and_makes_one_drawn_by_its_program(tmp_path, monkeypatch):
    # the whole of `make` on a made-up move: with no program the black part holds it; drawn by its program the move is made whole
    part = lambda **said: {'name': 'm', 'shader': 'FxDefault02', 'colors': {}, 'switches': {}, 'values': {}, 'maps': [], 'textures': ['web'], **said}
    # The cube's highlight table stands (design H2): it holds no move by itself; 160 is held by its black part.
    monkeypatch.setattr(made, 'table_picture', lambda waza, source, name, out_dir: 'pictures/lit_%s.png' % name)
    materials = {'cube': [part(switches={'Tex01Enable': True}, maps=[('HighLightTableTex', 0)])],
                 'black': [part(colors={'ConstantColor01': (0.0, 0.0, 0.0)})]}
    held = {name: {'file': 'models/%s.glb' % name, 'complete': True, 'source': name} for name in materials}
    monkeypatch.setattr(made, 'materials_of', lambda waza, source: materials[source])
    monkeypatch.setattr(made.lg, 'read', lambda data, number: {'number': number, 'unread': [], 'steps': [
        {'do': 'model', 'at': 0, 'handle': 1, 'file': 'cube.gfbmdl'}, {'do': 'model', 'at': 0, 'handle': 2, 'file': 'black.gfbmdl'},
        {'do': 'model_scale', 'at': 1, 'handle': 2}]})
    (tmp_path / 'waza' / 'sequence').mkdir(parents=True)
    for number in (159, 160):
        (tmp_path / 'waza' / 'sequence' / ('ew%03d.bseq' % number)).write_bytes(b'')
    out = tmp_path / 'out'
    manifest = {'particles': {}, 'models': held, 'moves': {'159': {}, '160': {}}}
    assert made.make(str(tmp_path / 'waza'), str(out), manifest) == []
    monkeypatch.setattr(made, 'program_of', lambda waza, source, material, out_dir: {'shader': 's', 'blend': 'premultiplied'} if source == 'black' else None)
    assert made.make(str(tmp_path / 'waza'), str(out), manifest) == [159, 160]
    wrote = json.loads((out / 'made' / '159.json').read_text())
    assert wrote['models'] == {'cube.gfbmdl': 'models/cube.glb', 'black.gfbmdl': 'models/black.glb'}


def test_setup_makes_the_stood_in_moves_without_their_unread_parts(tmp_path, monkeypatch):
    # the whole of `make`: THUNDER (87) without its cards with cut edges, HYDRO PUMP (56) whole now that its glow is read and HYPER BEAM
    # (63) whole now that its screen cards bend; the same made-up move under another number is held
    number_of = {}

    def read(data, number):
        number_of['now'] = number
        return {'move': number, 'game': 'letsgo', 'unread': [{'code': '0xa6', 'at': 1}] if number == 57 else [], 'steps': []}

    def merge(move, records, manifest):
        cards = [{'name': 'cloud', 'open_card': True}, {'name': 'spark'}] if number_of['now'] != 56 else [{'name': 'spark'}]
        return {'format': made.FORMAT, 'move': move, 'files': {'a.ptcl': cards}}

    monkeypatch.setattr(made.lg, 'read', read)
    monkeypatch.setattr(made, 'merge', merge)
    for step in ('lay', 'square_ends', 'open_cards'):
        monkeypatch.setattr(made, step, lambda *a: None)
    monkeypatch.setattr(made.points, 'bake', lambda *a: None)
    (tmp_path / 'waza' / 'sequence').mkdir(parents=True)
    numbers = (56, 57, 63, 87)
    for number in numbers:
        (tmp_path / 'waza' / 'sequence' / ('ew%03d.bseq' % number)).write_bytes(b'')
    out = tmp_path / 'out'
    manifest = {'particles': {}, 'models': {}, 'moves': {str(n): {} for n in numbers}}
    assert made.make(str(tmp_path / 'waza'), str(out), manifest) == [56, 63, 87]
    for number in (56, 63, 87):
        wrote = json.loads((out / 'made' / ('%d.json' % number)).read_text())
        shown = [(e['name'], e.get('draw')) for e in wrote['files']['a.ptcl']]
        cards = [('cloud', 'none' if number == 87 else None), ('spark', None)]
        assert wrote['move']['unread'] == [] and shown == ([('spark', None)] if number == 56 else cards)


def test_a_stood_in_move_drops_only_what_is_named_for_it():
    assert {n: made.STAND_INS.get(n) for n in (6, 56, 63, 87, 125)} == {6: None, 56: None, 63: None, 87: ('open',),
                                                                       125: None}      # 0x8c is read, the beam's cards bend, BONE CLUB's highlight is drawn
    # reports/held-moves-causes-1225: the moves one cause alone holds back, drawn with the stand-in of that cause.
    assert {made.STAND_INS[n] for n in (16, 18, 59, 97, 104, 114, 137, 142, 151, 227, 247, 257, 483)} == {('open',)}
    assert not {14, 20, 35, 122, 128, 134} & set(made.STAND_INS), 'highlight tables get no stand-in until their rule is read (D-1730)'
    assert 231 not in made.STAND_INS    # IRON TAIL: the shine of its tail model is read now (design H2)
    assert 152 not in made.STAND_INS    # CRABHAMMER's water names no picture we read: drawn, it is a flat blue slab over the screen


def test_a_lit_part_whose_shade_table_is_not_read_holds_its_move():
    # Celebrate (606): its box is a plain white picture shaded by the material's shade table; drawn without it the box's sides are
    # lost in the white light behind it. A plain effect model (a light table only) is not held.
    def part(*slots):
        return {'name': 'm', 'shader': 'FxDefault02', 'colors': {}, 'switches': {'Tex01Enable': True}, 'values': {}, 'maps': [(s, 0) for s in slots]}
    held = {'box': {'source': 'box/box.gfbmdl'}}
    models = {'box.gfbmdl': 'models/box.glb'}
    shaded = lambda materials: made.unshaded_part(models, held, lambda source: materials)
    assert shaded([part('Tex01WRAP', 'LightTableTex', 'ShadowToonTable')])
    assert not shaded([part('Tex01WRAP', 'LightTableTex')])
    move = {'unread': [], 'steps': []}
    assert made.lacks(move, {}, {}, unshaded=True) == ['a lit part whose shade table is not read']


def test_a_bare_part_drawn_by_its_shade_table_holds_no_move(tmp_path):
    # Celebrate's box since the converter draws a bare part by its own table: the made model carries the table's bands, so
    # nothing of it is unread. A part with a picture of its own does not take the table, and is still held.
    import json
    import struct
    def glb(base):
        material = {'name': 'm', 'pbrMetallicRoughness': {'baseColorTexture': {'index': 0}} if base else {}}
        text = json.dumps({'images': [{'uri': 'table-bands.png'}], 'materials': [material]}).encode()
        text += b' ' * (-len(text) % 4)
        with open(tmp_path / 'box.glb', 'wb') as f:
            f.write(struct.pack('<4sIIII', b'glTF', 2, 20 + len(text), len(text), 0x4E4F534A) + text)
    part = {'name': 'm', 'shader': 'FxDefault02', 'maps': [('ShadowToonTable', 0)], 'textures': ['table']}
    held = {'box': {'source': 'box/box.gfbmdl'}}
    shaded = lambda: made.unshaded_part({'box.gfbmdl': 'box.glb'}, held, lambda source: [part], str(tmp_path))
    glb(base=False)
    assert not shaded()
    glb(base=True)
    assert shaded()


def test_a_card_whose_shape_is_in_a_later_picture_is_cut_by_it_and_no_longer_held(tmp_path):
    """moves-held-kinds (68 moves, 34 by this alone): the first picture shows at its card's border and a later picture of the same
    emitter, clamped, of one cell and clear at its border, is the shape. One that is solid at its border is no shape."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    def save(name, edge, inner=255):
        img = Image.new('RGBA', (8, 8), (255, 255, 255, edge))
        img.paste((255, 255, 255, inner), (2, 2, 6, 6))
        img.save(tmp_path / 'pictures' / (name + '.png'))
    save('grain', 200)
    save('round', 0)
    save('solid', 255)
    slot = lambda n, name, wrap='clamp': {'slot': n, 'file': name, 'wrap': [wrap, wrap], 'across': 1, 'down': 1}
    emitters = [{'name': 'a'}, {'name': 'b'}]
    told = [{'name': 'a', 'slots': [slot(0, 'grain'), slot(1, 'round')]}, {'name': 'b', 'slots': [slot(0, 'grain'), slot(1, 'solid')]}]
    files = made.merge({}, {'p': emitters}, {'x/p': {'emitters': told}})['files']
    made.lay(files, {}, str(tmp_path))
    made.open_cards(files, str(tmp_path))
    cut, held = files['p']
    assert cut['picture']['file'] == 'made/pictures/grain-by-round.png' and 'open_card' not in cut
    assert held['picture']['file'] == 'pictures/grain.png' and held.get('open_card') is True
    assert not any('shapes' in e['picture'] for e in files['p'])


def lit_part(**over):
    """An effect model's material lit by a shade and a highlight table, as reports/moves-gate-design-1225.md 1.5 names it."""
    m = {'name': 'm', 'shader': 'FxDefault01', 'textures': ['lt', 'ht'], 'maps': [('LightTableTex', 0), ('HighLightTableTex', 1)],
         'colors': {'Shadow_Color': (0.557, 0.557, 0.557), 'HighLight_Color': (0.289, 0.134, 0.428), 'FresnelColor': (0.742, 0.344, 0.684),
                    'LastConstantColor': (0.222, 0.216, 0.13)},
         'values': {'ShadowRange': 1.081, 'HighLightRange': 1.226, 'FresnelStrengthCol': 53.195, 'FresnelPowerCol': 25.977},
         'switches': {'LightTableEnable': True, 'HighLightTableEnable': True, 'FresnelEnable': True}}
    for key, value in over.items():
        m[key] = dict(m[key], **value) if isinstance(value, dict) else value
    return m


def test_a_part_with_a_highlight_table_says_how_it_is_lit():
    look = made.look_of([lit_part()], lambda name: 'pictures/lit_%s.png' % name)['m']
    assert look == {'rim': [0.742, 0.344, 0.684], 'power': 25.977, 'rim_gain': 53.195,
                    'lit': {'shade': [0.557, 0.557, 0.557], 'shade_range': 1.081, 'shade_table': 'pictures/lit_lt.png',
                            'glint': [0.289, 0.134, 0.428], 'glint_range': 1.226, 'glint_table': 'pictures/lit_ht.png'}}
    bare = made.look_of([lit_part(maps=[('HighLightTableTex', 1)], colors={'Shadow_Color': (0.0, 0.0, 0.0)},
                                  switches={'LightTableEnable': False, 'FresnelEnable': False})], lambda name: name)['m']
    assert 'shade_table' not in bare['lit'] and bare['lit']['shade'] == [0.0, 0.0, 0.0] and bare['rim'] == [0.0, 0.0, 0.0]


def test_a_read_highlight_holds_no_move():
    held = {'glint': {'source': 'a'}}
    models = ['x/glint.gfbmdl']
    table = lambda source, name: name
    assert not made.glint_part(models, held, lambda _s: [lit_part()], table)
    assert made.glint_part(models, held, lambda _s: [lit_part()], lambda source, name: None)     # a table that does not export
    assert made.glint_part(models, held, lambda _s: [lit_part(switches={'SpecularEnable': True})], table)   # the gloss is not drawn yet
    assert not made.glint_part(models, held, lambda _s: [lit_part(shader='PokeDefault')], table)
    assert made.lacks({'unread': [], 'steps': []}, {}, {}, glinting=True) == ['a part whose highlight table is not read']


def test_the_last_colour_is_said():
    look = made.look_of([lit_part(switches={'Last_ConstantColor_Enable': True})], lambda name: name)['m']
    assert look['lit']['last'] == [0.222, 0.216, 0.13]


def test_a_word_the_file_says_is_not_overwritten_by_our_guess_of_two_colours(tmp_path):
    """D-1668: an emitter that has its file's colour word keeps it, two differing colours or not."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    Image.new('RGBA', (2, 1), (200, 200, 200, 90)).save(tmp_path / 'pictures' / 'p.png')
    files = {'f.ptcl': [{'name': 'a', 'colour': [[0, 1, 1, 1]], 'colour_2': [[0, 1, 1, 0]], 'combine': 'picture',
                         'picture': {'file': 'pictures/p.png', 'across': 1, 'down': 1, 'frames': 1}}]}
    made.lay(files, {'f.ptcl': {'p': {'map': (2, 3, 4, 5), 'fmt': 0x1c01}}}, str(tmp_path))
    assert files['f.ptcl'][0]['combine'] == 'picture'


def lg_laid(tmp_path, said, pictures=None, first=((200, 200, 200, 90), (0, 0, 0, 255))):
    """One emitter of a Let's Go file with a 2 x 1 picture (and `pictures`, by slot) and the words `said`: its record after `lay`, and the
    made picture's two pixels."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures', exist_ok=True)
    infos = {}
    for name, pixels in (('p', first), *(pictures or {}).values()):
        img = Image.new('RGBA', (2, 1))
        for x, pixel in enumerate(pixels):
            img.putpixel((x, 0), pixel)
        img.save(tmp_path / 'pictures' / (name + '.png'))
        infos[name] = {'map': (2, 3, 4, 5), 'fmt': 0x1c06}
    e = {'name': 'a', 'said': said, 'picture': {'file': 'pictures/p.png', 'across': 1, 'down': 1, 'frames': 1}}
    if pictures:
        e['pictures'] = {slot: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1} for slot, (name, _pixels) in pictures.items()}
    made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
    out = Image.open(tmp_path / e['picture']['file']).convert('RGBA')
    return e, [out.getpixel((0, 0)), out.getpixel((1, 0))]


def test_a_lets_go_pictures_alpha_comes_from_the_channel_its_block_names(tmp_path):
    """D-1668: 0x903 names the channel the alpha comes from; only the picture file's own channel map was read."""
    e, out = lg_laid(tmp_path / 'red', {'_AlphaTexture0Channel': 1})
    assert [p[3] for p in out] == [200, 0] and e['picture']['file'] == 'made/pictures/p-r.png' and 'said' not in e
    assert [p[3] for p in lg_laid(tmp_path / 'one', {'_AlphaTexture0Channel': 2})[1]] == [255, 255]
    assert lg_laid(tmp_path / 'own', {'_AlphaTexture0Channel': 0})[0]['picture']['file'] == 'pictures/p.png'


def test_a_streak_of_a_two_cell_sheet_drawn_twice_shows_the_whole_drawing(tmp_path):
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    # One drawing across the whole 8 by 4 picture, clear at its border: told as two cells, each half is cut open at the middle.
    alpha = Image.new('L', (8, 4), 0)
    alpha.paste(255, (1, 1, 7, 3))
    assert [alpha.getpixel((x, 1)) for x in (0, 3, 4, 7)] == [0, 255, 255, 0]      # the seam's two texels are equal
    Image.merge('RGBA', (alpha, alpha, alpha, alpha)).save(tmp_path / 'pictures' / 'burst.png')

    def emitter(draw, file='pictures/burst.png'):
        return {'name': draw, 'draw': draw, 'picture': {'file': file, 'across': 2, 'down': 1, 'drawn': [1, 1]}}

    Image.new('RGBA', (8, 4), (255, 255, 255, 255)).save(tmp_path / 'pictures' / 'beam.png')
    files = {'f.ptcl': [emitter('stretched'), emitter('stretched', 'pictures/beam.png')]}
    made.open_cards(files, str(tmp_path))
    burst, beam = files['f.ptcl']
    assert (burst['picture']['across'], burst['picture']['down']) == (1, 1) and 'open_card' not in burst
    # A picture that stays open either way keeps its cells, and a streak is not marked: its ends are its own shape.
    assert (beam['picture']['across'], beam['picture']['down']) == (2, 1) and 'open_card' not in beam and 'drawn' not in beam['picture']


def test_a_second_picture_lies_once_on_each_cell_of_the_first(tmp_path):
    """The card shows one cell of the first picture's sheet and the whole of the second over it: laid once over the sheet it was
    stretched across the cells, and a soft spot showed cut at every card's edge (Thunderbolt's sparks)."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name, alphas in (('p', (100, 100, 100, 100)), ('q', (100, 0))):
        img = Image.new('RGBA', (len(alphas), 1))
        for x, alpha in enumerate(alphas):
            img.putpixel((x, 0), (100, 100, 100, alpha))
        img.save(tmp_path / 'pictures' / (name + '.png'))
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in 'pq'}
    one = lambda name, across: {'file': 'pictures/%s.png' % name, 'across': across, 'down': 1, 'frames': across}
    for cells, expected in ((2, [200, 100, 200, 100]), (1, [209, 179, 121, 100])):     # one cell: stretched over it, as before
        e = {'name': 'a', 'said': {'_AlphaTexture1BlendType': 1}, 'picture': one('p', cells), 'pictures': {1: one('q', 1)}}
        made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
        out = Image.open(tmp_path / e['picture']['file']).convert('RGBA')
        assert [out.getpixel((x, 0))[3] for x in range(4)] == expected, cells


def test_a_lets_go_second_picture_joins_as_its_block_says(tmp_path):
    """D-1668: 0x8fa and 0x8fd say how the second picture joins the first (multiplied, added, taken away), 0x8fb and 0x8fe the third."""
    first, second = ((100, 100, 100, 100),) * 2, ('q', ((100, 100, 100, 100),) * 2)
    alphas = {}
    for blend in (0, 1, 2):
        said = {'_ColorTexture1BlendType': 0, '_AlphaTexture1BlendType': blend}
        e, out = lg_laid(tmp_path / str(blend), said, pictures={1: second}, first=first)
        alphas[blend] = out[0][3]
        assert 'pictures' not in e
    assert alphas == {0: 39, 1: 200, 2: 0}
    third = ('r', ((10, 10, 10, 10),) * 2)
    said = {'_AlphaTexture1BlendType': 1, '_AlphaTexture2BlendType': 1}
    assert lg_laid(tmp_path / 'three', said, pictures={1: second, 2: third}, first=first)[1][0][3] == 210
    alone = lg_laid(tmp_path / 'alone', {'_AlphaTexture1BlendType': 1}, first=first)
    assert alone[0]['picture']['file'] == 'pictures/p.png'


def test_a_lets_go_sliding_mesh_says_how_its_second_pictures_alpha_joins(tmp_path):
    """A mesh whose two pictures slide apart cannot be joined into one: the player joins them, so the record says how (the second's alpha
    added or taken away, and its colour's the same way, D-1699); a third picture is not worn, as before."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q', 'r'):
        Image.new('RGBA', (2, 1), (100, 100, 100, 100)).save(tmp_path / 'pictures' / (name + '.png'))
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in 'pqr'}
    one = lambda name: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1}

    def laid(said):
        e = {'name': 'a', 'mesh': {}, 'said': said, 'picture': {**one('p'), 'frames': 1, 'second': one('q')}, 'pictures': {1: one('q'), 2: one('r')}}
        made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
        return e['picture']['second'].get('join'), e['picture']['second'].get('colour_join')

    assert laid({'_AlphaTexture1BlendType': 1, '_AlphaTexture2BlendType': 1, '_ColorTexture2BlendType': 1}) == ('add', None)
    assert laid({'_AlphaTexture1BlendType': 2}) == ('subtract', None)
    assert laid({'_AlphaTexture1BlendType': 0}) == (None, None)
    assert laid({'_ColorTexture1BlendType': 1, '_AlphaTexture1BlendType': 1}) == ('add', 'add')
    assert laid({'_ColorTexture1BlendType': 2}) == (None, 'subtract')


def test_a_sliding_meshs_second_picture_is_sampled_by_its_own_channels(tmp_path):
    """HYPER BEAM's star (ew063_hitbeam hit_ring): 0x904 says 2, the second picture's alpha is not read (its program takes .xyz of it);
    worn as stored its alpha multiplied the first's at another place, and the star was a torn ring with gaps."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q'):
        Image.new('RGBA', (2, 1), (100, 100, 100, 40)).save(tmp_path / 'pictures' / (name + '.png'))
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in 'pq'}
    one = lambda name: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1}

    def laid(channel):
        said = {'_AlphaTexture1BlendType': 0, '_AlphaTexture1Channel': channel}
        e = {'name': 'a', 'mesh': {}, 'said': said, 'picture': {**one('p'), 'frames': 1, 'second': one('q')}, 'pictures': {1: one('q')}}
        made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
        return [Image.open(tmp_path / e['picture'][k]['file'] if k else tmp_path / e['picture']['file']).convert('RGBA').getpixel((0, 0))[3]
                for k in (None,)] + [Image.open(tmp_path / e['picture']['second']['file']).convert('RGBA').getpixel((0, 0))[3]]

    assert laid(2) == [40, 255]      # not read: whole
    assert laid(1) == [40, 100]      # its alpha is its red
    assert laid(0) == [40, 40]


def test_a_join_that_would_leave_a_card_open_at_its_edge_is_held_within_its_first_picture(tmp_path):
    """TRI ATTACK, MEGAHORN and SUPERPOWER each hold a card ('tubu') whose cloud picture, added to the alpha of a round one, would
    draw it as a square. D-1713 dropped that whole join, which left a smooth ball: the joined alpha is held within twice the first
    picture's own instead, so the cloud breaks the edge and nothing shows outside the first picture."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    round_ = Image.new('RGBA', (8, 8), (100, 100, 100, 0))
    round_.paste((100, 100, 100, 100), (2, 2, 6, 6))
    round_.save(tmp_path / 'pictures' / 'p.png')
    cloud = Image.new('RGBA', (8, 8), (100, 100, 100, 200))
    cloud.paste((100, 100, 100, 20), (4, 0, 8, 8))
    cloud.save(tmp_path / 'pictures' / 'full.png')
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in ('p', 'full')}
    one = lambda name: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1}
    said = {'_AlphaTexture1BlendType': 1}
    tubu = {'name': 'tubu', 'said': dict(said), 'picture': {**one('p'), 'frames': 1}, 'pictures': {1: one('full')}}
    other = {'name': 'ring', 'said': dict(said), 'picture': {**one('p'), 'frames': 1}, 'pictures': {1: one('p')}}
    files = {'ew161_fire_tail.ptcl': [tubu, other]}
    made.lay(files, {'ew161_fire_tail.ptcl': infos}, str(tmp_path))
    made.open_cards(files, str(tmp_path))
    assert tubu['picture']['file'].startswith('made/pictures/p-x') and tubu['picture']['file'].endswith('-held.png')
    with Image.open(tmp_path / tubu['picture']['file']) as img:
        alpha = img.convert('RGBA').getchannel('A')
    # thick cloud: twice the first's 100; thin cloud: the sum; outside the first picture: nothing
    assert (alpha.getpixel((2, 3)), alpha.getpixel((5, 3)), alpha.getpixel((0, 3)), alpha.getpixel((3, 0))) == (200, 120, 0, 0)
    assert other['picture']['file'].startswith('made/pictures/p-x')
    assert not any(e.get('open_card') for e in (tubu, other))


def test_the_join_kind_is_switched_on():
    from moves import lg_particles
    assert 'join' in lg_particles.ON


def test_a_trail_that_fades_out_at_its_tail_is_not_held_for_that_end(tmp_path):
    """D-1668: the picture's right end lies at the trail's tail; where the file fades the strip to nothing there, a picture solid to that
    edge ends in nothing seen. A long side still shows."""
    from PIL import Image
    (tmp_path / 'made' / 'pictures').mkdir(parents=True)
    end = Image.new('RGBA', (4, 4), (0, 0, 0, 0))
    for y in range(1, 3):
        end.putpixel((3, y), (255, 255, 255, 255))
    end.save(tmp_path / 'made' / 'pictures' / 'end.png')

    def marked(alpha):
        files = {'a.ptcl': [{'trail': {'life': 0.5, 'alpha': alpha}, 'blend': 'over', 'picture': {'file': 'made/pictures/end.png'}}]}
        made.square_ends(files, str(tmp_path))
        return 'solid_edge' in files['a.ptcl'][0]['trail']

    assert marked([[0.0, 1.0]]) and not marked([[0.0, 1.0], [1.0, 0.0]])


def test_a_trail_that_starts_at_its_tail_has_its_pictures_top_there(tmp_path):
    """Lying across, a trail's two ends are the picture's top and bottom; which of them is at the head is the trail's `first`."""
    from PIL import Image
    (tmp_path / 'made' / 'pictures').mkdir(parents=True)
    top = Image.new('RGBA', (4, 4), (0, 0, 0, 0))
    for x in range(1, 3):
        top.putpixel((x, 0), (255, 255, 255, 255))
    top.save(tmp_path / 'made' / 'pictures' / 'top.png')

    def marked(**more):
        trail = {'life': 0.5, 'alpha': [[0.0, 1.0], [1.0, 0.0]], 'lay': 'across', **more}
        files = {'a.ptcl': [{'trail': trail, 'blend': 'over', 'picture': {'file': 'made/pictures/top.png'}}]}
        made.square_ends(files, str(tmp_path))
        return 'solid_edge' in files['a.ptcl'][0]['trail']

    assert marked() and not marked(first='tail')


def test_the_game_is_said_to_play_a_models_turn_to_a_pokemon_and_no_longer_a_drawing_mode():
    assert 'model_turn_to' in made.PLAYED and 'model_mode' not in made.PLAYED


def test_the_game_is_said_to_play_a_model_that_goes_with_a_point():
    assert 'model_follow' in made.PLAYED


def test_a_two_turn_move_is_made_from_both_its_files_or_not_at_all(tmp_path, monkeypatch):
    # FLY's strike file is its `_attack` part; the other file is the first turn's. SKY ATTACK here has a strike that does not pass.
    def read(data, number):
        at, held = {b'first': (1, False), b'strike': (2, False), b'bad': (2, True)}[data]
        return {'move': number, 'game': 'letsgo', 'steps': [{'do': 'cry', 'at': at, 'to': at}], 'unread': [{'code': '0xa6', 'at': 1}] if held else []}

    monkeypatch.setattr(made.lg, 'read', read)
    monkeypatch.setattr(made, 'of_the_game', lambda numbers: numbers)
    monkeypatch.setattr(made, 'merge', lambda move, records, manifest: {'format': made.FORMAT, 'move': move, 'files': {}})
    for step in ('lay', 'square_ends', 'open_cards'):
        monkeypatch.setattr(made, step, lambda *a: None)
    monkeypatch.setattr(made.points, 'bake', lambda *a: None)
    (tmp_path / 'waza' / 'sequence').mkdir(parents=True)
    for name, data in (('ew019', b'first'), ('ew019_attack', b'strike'), ('ew143', b'first'), ('ew143_attack', b'bad')):
        (tmp_path / 'waza' / 'sequence' / (name + '.bseq')).write_bytes(data)
    out = tmp_path / 'out'
    manifest = {'particles': {}, 'models': {}, 'moves': {'19': {}, '143': {}}}
    assert made.make(str(tmp_path / 'waza'), str(out), manifest) == [19]
    assert sorted(p.name for p in (out / 'made').iterdir()) == ['19.json', '19_charge.json']
    cries = {name: json.loads((out / 'made' / name).read_text())['move']['steps'][0]['at'] for name in ('19.json', '19_charge.json')}
    assert cries == {'19.json': 2, '19_charge.json': 1}
    made.prune(str(out), 'letsgo', set())                  # a move no longer made leaves neither file
    assert list((out / 'made').glob('*.json')) == []
    assert 'away' in made.PLAYED and 'camera_twist' in made.PLAYED


def test_thunder_wave_is_made_without_its_unnamed_command():
    assert made.STAND_INS.get(86) == ('0x1b',)


def test_a_lets_go_record_that_shows_the_others_again_is_read():
    from moves import lg
    from test_move_lg import record, timeline
    got = lg.read(timeline(record(16, 16, 0, 0x1b, (0,)), record(40, 40, 1, 0x1b, (1,))), 4)
    assert [(s['do'], s['at'], s['visible']) for s in got['steps']] == [('visible_others', 16, 0), ('visible_others', 40, 1)]
    assert not got['unread']


def test_a_sheet_drawn_twice_along_an_axis_has_half_as_many_cells_where_that_closes_its_cards(tmp_path):
    from PIL import Image, ImageDraw
    os.makedirs(tmp_path / 'pictures')
    sheet = Image.new('RGBA', (16, 4), (0, 0, 0, 0))     # two whole puffs side by side, told as four cells drawn twice across
    for left in (1, 9):
        ImageDraw.Draw(sheet).rectangle((left, 1, left + 5, 2), fill=(255, 255, 255, 255))
    sheet.save(tmp_path / 'pictures' / 'two.png')
    slot = {'picture': 'two', 'file': 'two', 'slot': 0, 'across': 4, 'down': 1, 'cells': 4, 'frames': 1, 'repeat': [2, 1], 'wrap': ['mirror', 'mirror']}
    out = made.merge({'steps': []}, {'x.ptcl': [{'name': 'a'}]}, {'x/x.ptcl': {'emitters': [{'name': 'a', 'slots': [slot]}]}})
    made.open_cards(out['files'], str(tmp_path))
    e = out['files']['x.ptcl'][0]
    assert e['picture'] == {'file': 'pictures/two.png', 'across': 2, 'down': 1, 'frames': 1} and 'open_card' not in e


def test_an_emitter_the_game_fades_by_depth_keeps_its_soft_distance():
    out = made.merge({'steps': []}, {'x.ptcl': [{'name': 'smoke'}, {'name': 'flash'}]},
                     {'x/x.ptcl': {'emitters': [{'name': 'smoke', 'slots': [], 'soft': 0.005}, {'name': 'flash', 'slots': []}]}})
    assert out['files']['x.ptcl'] == [{'name': 'smoke', 'soft': 0.005}, {'name': 'flash'}]


def test_a_model_whose_material_names_pictures_its_file_holds_none_of_is_said(tmp_path):
    """IRON TAIL's ground crack lay as a flat lavender sheet over the floor: its pictures are its shape, and none was made."""
    import json
    import struct
    def glb(name, images):
        doc = json.dumps({'images': images} if images else {}).encode()
        (tmp_path / name).write_bytes(b'glTF' + struct.pack('<II', 2, 20 + len(doc)) + struct.pack('<I', len(doc)) + b'JSON' + doc)
    glb('crack.glb', [])
    glb('hand.glb', [])
    glb('coin.glb', [{'uri': 'a.png'}])
    glb('bone.glb', [])
    materials = {'crack': [{'shader': 'FxMulti01', 'maps': [('Tex01WRAP', 0), ('MaskTexWRAP', 1)]}],
                 'hand': [{'shader': 'FxMulti01', 'maps': [('LightTableTex', 0)]}],
                 'coin': [{'shader': 'FxMulti01', 'maps': [('Tex01WRAP', 0)]}],
                 # A plain body: the reader has read its picture and given it the colour the file names (BONE CLUB's bone).
                 'bone': [{'shader': 'FxDefault01', 'maps': [('Tex01WRAP', 0), ('LightTableTex', 1)]}]}
    models = {n + '.gfbmdl': n + '.glb' for n in materials}
    held = {n: {'source': n} for n in materials}
    assert made.bare_models(models, str(tmp_path), held, materials.get) == ['crack.gfbmdl']
    # One whose materials are drawn by their own program reads its pictures there.
    assert made.bare_models(models, str(tmp_path), held, materials.get, {'crack.glb': {'m': {'program': {}}}}) == []


def test_a_further_picture_that_lies_in_another_file_shapes_the_card_like_one_of_its_own():
    grain = {'slot': 0, 'picture': 'g', 'file': 'g', 'across': 1, 'down': 1, 'frames': 1, 'wrap': ['repeat', 'repeat']}
    shape = {'slot': 1, 'picture': 's', 'file': None, 'across': 1, 'down': 1, 'frames': 1, 'wrap': ['clamp', 'clamp']}
    own = {'emitters': [{'name': 'smoke', 'slots': [grain], 'unnamed': [(1, 7)]}]}
    again = {'emitters': [{'name': 'smoke', 'slots': [grain, shape]}]}
    further = made.borrowed_further(own, again, lambda slot: slot['picture'] + '-far')
    assert further == {(0, 'smoke'): [dict(shape, file='s-far')]}
    held = {'x/x.ptcl': {'emitters': [{'name': 'smoke', 'slots': [grain]}]}}
    whole = made.with_further(held, {'x.ptcl': further})
    out = made.merge({'steps': []}, {'x.ptcl': [{'name': 'smoke'}]}, whole)
    assert out['files']['x.ptcl'][0]['picture']['mask'] == 's-far'
    assert held['x/x.ptcl']['emitters'][0]['slots'] == [grain]     # Setup's own list is left as it was


def test_a_picture_no_files_table_names_is_the_one_its_own_file_holds_unnamed():
    held = {'ring': 1, 'heart': 2}
    assert made.own_unnamed({7}, ['ring'], held) == {7: 'heart'}           # infatuation's hearts
    assert made.own_unnamed({7, 8}, ['ring'], held) == {}                  # which is which is not said
    assert made.own_unnamed({7}, [], held) == {}                           # nor where two are unnamed
    assert made.own_unnamed(set(), ['ring'], held) == {}
def test_the_gloss_is_said_and_holds_no_move():
    coin = lit_part(maps=[('LightTableTex', 0), ('HighLightTableTex', 1), ('SpecularTexture', 2)], textures=['lt', 'ht', 'hlm'],
                    switches={'SpecularEnable': True}, values={'SpecularPhongPow': 3.0})
    look = made.look_of([coin], lambda name: name)['m']
    assert (look['lit']['gloss'], look['lit']['gloss_power']) == ('hlm', 3.0)
    held = {'glint': {'source': 'a'}}
    assert not made.glint_part(['x/glint.gfbmdl'], held, lambda _s: [coin], lambda source, name: name)
    assert made.glint_part(['x/glint.gfbmdl'], held, lambda _s: [coin], lambda source, name: None if name == 'hlm' else name)
    assert 6 not in made.STAND_INS




def _sky(tmp_path, **more):
    """A made-up move of one card drawn from two pictures: the first is solid to its sides, the second shuts them."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures', exist_ok=True)
    Image.new('RGBA', (8, 8), (255, 255, 255, 255)).save(tmp_path / 'pictures' / 'flow.png')
    shut = Image.new('RGBA', (8, 8), (255, 255, 255, 0))
    shut.paste((255, 255, 255, 255), (2, 2, 6, 6))
    shut.save(tmp_path / 'pictures' / 'shut.png')
    words = {'_ColorTexture1BlendType': 0, '_AlphaTexture1BlendType': 0, '_ColorTexture0Channel': 0, '_AlphaTexture0Channel': 0,
             '_ColorTexture1Channel': 0, '_AlphaTexture1Channel': 0}
    emitter = {'name': 'a', 'blend': 'over', 'said': words, 'pictures': {1: {'file': 'pictures/shut.png', 'across': 1, 'down': 1}},
               'picture': {'file': 'pictures/flow.png', 'across': 1, 'down': 1, 'frames': 1},
               'places': [{'slide': [0.0, -0.036], 'chance': [1.0, 1.0]}, {}], **more}
    slots = [{'slot': k, 'picture': n, 'file': n, 'across': 1, 'down': 1, 'cells': 1, 'frames': 1, 'wrap': ['mirror', 'mirror'], 'repeat': [1, 1]}
             for k, n in enumerate(('flow', 'shut'))]
    manifest = {'f/f.ptcl': {'emitters': [{'name': 'a', 'slots': slots}]}}
    before = {'f.ptcl': [emitter]}
    files = copy.deepcopy(before)
    for e in files['f.ptcl']:
        e.pop('said', None), e.pop('pictures', None)
    files['f.ptcl'][0]['open_card'] = True
    infos = {'f.ptcl': {}}
    return files, before, manifest, infos


def test_a_held_moves_open_card_of_two_pictures_is_laid_apart(tmp_path):
    files, before, manifest, infos = _sky(tmp_path)
    made.apart(files, before, manifest, infos, str(tmp_path))
    e = files['f.ptcl'][0]
    assert e['picture']['file'] == 'pictures/flow.png'                    # nothing is baked into the first
    assert e['picture']['second']['file'] == 'pictures/shut.png'
    assert e['picture']['wrap'] == [['mirror', 'mirror'], ['mirror', 'mirror']]
    assert e['places'] == [{'slide': [0.0, -0.036], 'chance': [1.0, 1.0]}, {}]
    assert 'open_card' not in e and 'said' not in e and 'pictures' not in e


def test_a_second_picture_from_another_file_is_laid_apart_too(tmp_path):
    files, before, manifest, infos = _sky(tmp_path)
    emitters = manifest['f/f.ptcl']['emitters']
    emitters[0]['unnamed'] = [(1, 7)]                                      # its slot is in the list: found
    made.apart(files, before, manifest, infos, str(tmp_path))
    assert files['f.ptcl'][0]['picture']['second']['file'] == 'pictures/shut.png'


def test_a_move_with_no_open_card_and_one_with_a_stand_in_keep_their_records(tmp_path):
    # (where the blocks say nothing of a picture's place: a card that says one is laid apart in any move, below)
    for stood, marked in (((), False), (('open',), True)):
        files, before, manifest, infos = _sky(tmp_path, places=[{}, {}, {}])
        if not marked:
            del files['f.ptcl'][0]['open_card']
        was = copy.deepcopy(files)
        for e in was['f.ptcl']:
            e.pop('places')
        made.apart(files, before, manifest, infos, str(tmp_path), stood)
        assert files == was, (stood, marked)


def test_every_two_picture_card_that_says_a_place_is_laid_by_each_pictures_own(tmp_path):
    # BITE's teeth: two pictures, the move passing. Baked into one, each picture's start and size were lost.
    places = [{'at': [0.5, 0.0], 'times': [2.0, 1.0]}, {'slide': [0.0, 0.3], 'at': [0.0, -0.488], 'times': [0.2, 1.0]}, {}]
    for stood in ((), ('open',)):
        files, before, manifest, infos = _sky(tmp_path, places=places)
        del files['f.ptcl'][0]['open_card']
        made.apart(files, before, manifest, infos, str(tmp_path), stood)
        e = files['f.ptcl'][0]
        assert e['places'] == places[:2] and e['picture']['second']['file'] == 'pictures/shut.png', stood


def test_a_card_with_something_not_drawn_stays_as_it_was_and_open(tmp_path):
    for more in ({'shifted': True}, {'blend': 'subtract'}):
        files, before, manifest, infos = _sky(tmp_path, **more)
        made.apart(files, before, manifest, infos, str(tmp_path))
        e = files['f.ptcl'][0]
        assert e['open_card'] and 'second' not in e['picture'] and 'places' not in e and 'shifted' not in e, more
    files, before, manifest, infos = _sky(tmp_path)
    emitters = manifest['f/f.ptcl']['emitters']
    emitters[0]['unnamed'] = [(2, 7)]                                      # a third picture that was not found
    made.apart(files, before, manifest, infos, str(tmp_path))
    assert files['f.ptcl'][0]['open_card']


def _one_card(tmp_path, place, **slot):
    """`_sky` with one picture alone, its own set `place`."""
    files, before, manifest, infos = _sky(tmp_path, places=[place, {}])
    for record in (files['f.ptcl'][0], before['f.ptcl'][0]):
        record.pop('pictures', None), record.pop('open_card', None)
    manifest['f/f.ptcl']['emitters'][0]['slots'] = [dict(manifest['f/f.ptcl']['emitters'][0]['slots'][0], **slot)]
    files['f.ptcl'][0]['places'] = [place, {}]
    made.apart(files, before, manifest, infos, str(tmp_path))
    return files['f.ptcl'][0]


def test_a_one_picture_card_with_times_or_a_place_is_laid_by_its_own_set(tmp_path):
    # CRUNCH's upper teeth: five teeth on a picture that lies twice across, mirrored.
    place = {'at': [0.5, 0.0], 'times': [2.0, 1.0]}
    e = _one_card(tmp_path, place)
    assert e['places'] == [place] and e['picture']['wrap'] == [['mirror', 'mirror']]
    assert 'second' not in e['picture']


def test_a_card_whose_picture_another_file_holds_is_laid_by_its_own_set(tmp_path):
    # CRUNCH's teeth: their one picture lies in another particle file, so the list names no slot for them.
    place = {'at': [0.5, 0.0], 'times': [2.0, 1.0]}
    files, before, manifest, infos = _sky(tmp_path, places=[place, {}])
    for record in (files['f.ptcl'][0], before['f.ptcl'][0]):
        record.pop('pictures', None), record.pop('open_card', None)
    files['f.ptcl'][0]['places'] = [place, {}]
    emitter = manifest['f/f.ptcl']['emitters'][0]
    lent = {'f.ptcl': {(0, emitter['name']): emitter['slots'][0]}}
    emitter['slots'] = []
    told = made.with_lent(manifest, lent)
    assert emitter['slots'] == [], 'the list given is left as it was'
    made.apart(files, before, told, infos, str(tmp_path))
    e = files['f.ptcl'][0]
    assert e['places'] == [place] and e['picture']['wrap'] == [['mirror', 'mirror']]


def test_a_one_picture_card_that_only_turns_takes_its_set(tmp_path):
    """A set that only turns its picture (`turn`: a frame, at the start, by each particle's chance; the set's bytes from 48) or
    only lays it by chance (`chance`, from 16) is read where the emitter's own program loads those bytes (`read_places`), and the
    player draws both (`placed`). This test held such a card to its plain record with no reason said; the card then stood as its
    picture lies, where the game turns it."""
    for place in ({'turn': [0.0, 0.0, 1.0]}, {'chance': [1.0, 1.0]}):
        e = _one_card(tmp_path, place)
        assert e['places'] == [place] and e['picture']['wrap'], place


def test_a_one_picture_sheet_keeps_its_record(tmp_path):
    e = _one_card(tmp_path, {'times': [2.0, 1.0]}, across=4)
    assert 'places' not in e


def _third(tmp_path, words):
    """`_sky` with a third picture that lies clamped, its join and channel words `words`."""
    from PIL import Image
    files, before, manifest, infos = _sky(tmp_path)
    Image.new('RGBA', (8, 8), (255, 0, 0, 128)).save(tmp_path / 'pictures' / 'mask.png')
    before['f.ptcl'][0]['said'].update(words)
    before['f.ptcl'][0]['pictures'][2] = {'file': 'pictures/mask.png', 'across': 1, 'down': 1}
    manifest['f/f.ptcl']['emitters'][0]['slots'].append(
        {'slot': 2, 'picture': 'mask', 'file': 'mask', 'across': 1, 'down': 1, 'cells': 1, 'frames': 1, 'wrap': ['clamp', 'clamp'], 'repeat': [1, 1]})
    made.apart(files, before, manifest, infos, str(tmp_path))
    return files['f.ptcl'][0]


def test_a_three_picture_card_is_laid_apart_and_not_open(tmp_path):
    e = _third(tmp_path, {'_AlphaTexture2BlendType': 0, '_ColorTexture2BlendType': 0})
    assert e['picture']['third']['file'] == 'pictures/mask.png' and len(e['picture']['wrap']) == 3
    assert e['picture']['wrap'][2] == ['clamp', 'clamp'] and 'open_card' not in e


def test_the_alpha_words_2_2_0_leave_the_third_pictures_alpha_alone(tmp_path):
    from PIL import Image
    e = _third(tmp_path, {'_AlphaTexture0Channel': 2, '_AlphaTexture1Channel': 2, '_AlphaTexture2Channel': 0})
    for one, alpha in ((e['picture'], 255), (e['picture']['second'], 255), (e['picture']['third'], 128)):
        with Image.open(tmp_path / one['file']) as img:
            assert img.convert('RGBA').getextrema()[3] == (alpha, alpha), one['file']


def test_three_pictures_keep_each_its_own_join(tmp_path):
    e = _third(tmp_path, {'_AlphaTexture1BlendType': 1, '_AlphaTexture2BlendType': 0})    # (p0 + p1) x p2
    assert e['picture']['second']['join'] == 'add' and 'join' not in e['picture']['third']


def test_a_move_of_two_picture_tails_passes_once_laid_apart(tmp_path):
    files, before, manifest, infos = _sky(tmp_path, draw='own')
    move = {'unread': [], 'steps': [{'do': 'particle', 'file': 'f.ptcl', 'handle': 1}]}
    assert made.lacks(move, files, {}) == ['a card open at its edge']
    made.apart(files, before, manifest, infos, str(tmp_path))
    assert made.lacks(move, files, {}) == []


def test_a_streak_of_a_held_move_is_laid_apart_with_its_card_twin(tmp_path):
    files, before, manifest, infos = _sky(tmp_path, draw='stretched')
    del files['f.ptcl'][0]['open_card']                                    # a streak is never marked: another card of the move is
    files['g.ptcl'] = [{'name': 'held', 'open_card': True}]
    before['g.ptcl'] = [{'name': 'held'}]
    made.apart(files, before, manifest, infos, str(tmp_path))
    e = files['f.ptcl'][0]
    assert e['draw'] == 'stretched' and e['picture']['second']['file'] == 'pictures/shut.png' and e['places']


def test_a_streak_of_a_move_with_nothing_open_stays_as_it_was(tmp_path):
    # (where its blocks say nothing of a picture's place)
    files, before, manifest, infos = _sky(tmp_path, draw='stretched', places=[{}, {}, {}])
    del files['f.ptcl'][0]['open_card']
    made.apart(files, before, manifest, infos, str(tmp_path))
    assert 'second' not in files['f.ptcl'][0]['picture'] and 'places' not in files['f.ptcl'][0]


def test_a_streak_of_a_passing_move_lays_its_pictures_by_their_own_blocks(tmp_path):
    places = [{'slide': [0.0, -0.036]}, {'at': [0.25, 0.0]}, {}]
    files, before, manifest, infos = _sky(tmp_path, draw='stretched', places=places)
    del files['f.ptcl'][0]['open_card']
    made.apart(files, before, manifest, infos, str(tmp_path))
    e = files['f.ptcl'][0]
    assert e['places'] == places[:2] and e['picture']['second']['file'] == 'pictures/shut.png'


def test_a_streak_takes_only_the_blocks_its_program_reads():
    where = [{'slide': [0.0, 0.3]}, {'at': [0.25, 0.0]}, {'at': [0.5, 0.0]}]
    first = 'LDC.F32X4 R1, buf6[704];'
    assert made.lg_particles.read_places(where, first + ' LDC.F32X4 R2, buf6[784];') == [where[0], where[1], {}]
    assert made.lg_particles.read_places(where, first) == [where[0], {}, {}]
    assert made.lg_particles.read_places(where, 'MOV.F R0, R1;') is None
    assert made.lg_particles.read_places(where, None) is None


def _shifting(third=None, unnamed=(), **said):
    """A shifting card of slot 0 (the map) and slot 1 (what is seen), with `third` as slot 2."""
    slot = lambda k, stem: {'slot': k, 'file': stem, 'across': 1, 'down': 1, 'frames': 1, 'wrap': ['clamp', 'clamp'], 'repeat': [1, 1]}
    slots = [slot(0, 'map'), slot(1, 'flame')] + ([third] if third else [])
    e = {'name': 'a', 'said': dict(said), 'shift': [0.1, 0.1], 'bend_over': [[1, 1, 1, 0]], 'places': [{}, {}, {'at': [0.25, 0.0]}]}
    made.shifted(e, slots[1], slots[0], slots, unnamed)
    return e, slot


def test_a_shifting_card_wears_its_third_picture_by_its_own_words_and_place():
    third = _shifting()[1](2, 'round')
    e = _shifting(third, _AlphaTexture2BlendType=1)[0]
    worn = e['picture']['third']
    assert (worn['file'], worn['join'], 'colour_join' in worn) == ('pictures/round.png', 'add', False)
    assert e['mask'] == {'at': [0.25, 0.0]} and e['picture']['wrap'][2] == ['clamp', 'clamp'] and 'unmasked' not in e
    assert 'third' not in _shifting()[0]['picture']


def test_a_shifting_card_whose_third_picture_is_not_read_is_open_checked():
    for e in (_shifting(unnamed=[(2, 7)])[0], _shifting(_shifting()[1](2, None))[0]):
        assert e['unmasked'] and 'third' not in e['picture'] and made.card(e)
    assert not made.card(_shifting()[0])


def test_the_mask_of_a_shifting_card_is_shaped_by_its_channel_word(tmp_path):
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for stem in ('map', 'flame', 'round'):
        Image.new('RGBA', (4, 4), (255, 255, 255, 128)).save(tmp_path / 'pictures' / (stem + '.png'))
    third = _shifting()[1](2, 'round')
    e = _shifting(third, _AlphaTexture2Channel=2)[0]
    made.lay({'f.ptcl': [e]}, {}, str(tmp_path))
    with Image.open(tmp_path / e['picture']['third']['file']) as img:
        assert img.convert('RGBA').getextrema()[3] == (255, 255)


def test_setups_log_gives_a_card_laid_apart_its_alpha_at_each_border(tmp_path, capsys):
    from PIL import Image
    files, before, manifest, infos = _sky(tmp_path)
    made.apart(files, before, manifest, infos, str(tmp_path))
    said = 'card laid apart: f.ptcl a; largest alpha at its left 0.00, right 0.00, top 0.00, bottom 0.00'
    assert said in capsys.readouterr().out
    # The second picture open to the left alone: the card shows there and nowhere else.
    files, before, manifest, infos = _sky(tmp_path)
    shut = Image.new('RGBA', (8, 8), (255, 255, 255, 0))
    shut.paste((255, 255, 255, 255), (0, 2, 6, 6))
    shut.save(tmp_path / 'pictures' / 'shut.png')
    made.apart(files, before, manifest, infos, str(tmp_path))
    assert made.edges(files['f.ptcl'][0], str(tmp_path)) == [1.0, 0.0, 0.0, 0.0]


def test_a_picture_the_export_draws_twice_keeps_its_numbers_and_a_mirrored_one_then_repeats(tmp_path):
    files, before, manifest, infos = _sky(tmp_path)
    manifest['f/f.ptcl']['emitters'][0]['slots'][0]['repeat'] = [2, 1]
    made.apart(files, before, manifest, infos, str(tmp_path))
    e = files['f.ptcl'][0]
    assert e['picture']['wrap'][0] == ['repeat', 'mirror'] and e['places'][0]['slide'] == [0.0, -0.036] and 'open_card' not in e


def test_a_card_whose_second_picture_is_in_the_third_slot_is_laid_apart_by_that_slots_words(tmp_path):
    from PIL import Image
    files, before, manifest, infos = _sky(tmp_path)
    Image.new('RGBA', (8, 8), (255, 255, 255, 255)).save(tmp_path / 'pictures' / 'mask.png')
    e = before['f.ptcl'][0]
    e['said']['_ColorTexture2BlendType'] = 1
    e['pictures'] = {2: {'file': 'pictures/mask.png', 'across': 1, 'down': 1}}
    e['places'] = [{'slide': [0.0, -0.036]}, {}, {'at': [0.25, 0.0]}]
    slots = manifest['f/f.ptcl']['emitters'][0]['slots']
    slots[1] = {**slots[1], 'slot': 2, 'picture': 'mask', 'file': 'mask'}
    made.apart(files, before, manifest, infos, str(tmp_path))
    e = files['f.ptcl'][0]
    assert e['picture']['second']['file'] == 'pictures/mask.png' and e['picture']['second']['colour_join'] == 'add'
    assert e['places'] == [{'slide': [0.0, -0.036]}, {'at': [0.25, 0.0]}] and 'third' not in e['picture'] and 'open_card' not in e


def ringed(tmp_path, border, inside, alpha=255, size=4):
    """A made-up picture of one colour on its border and another inside, with the alpha everywhere."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures', exist_ok=True)
    name = 'ring%d_%d_%d.png' % (border, inside, alpha)
    img = Image.new('RGBA', (size, size), (border, border, border, alpha))
    img.paste((inside, inside, inside, alpha), (1, 1, size - 1, size - 1))
    img.save(tmp_path / 'pictures' / name)
    return {'file': 'pictures/' + name, 'across': 1, 'down': 1}


def opened(tmp_path, **emitter):
    made.open_cards({'a': [emitter]}, str(tmp_path))
    return bool(emitter.get('open_card'))


def test_added_light_with_a_black_second_colour_shows_nothing_at_a_black_border(tmp_path):
    picture = ringed(tmp_path, 0, 255)
    said = dict(picture=picture, blend='add', combine='mix')
    assert not opened(tmp_path, colour_2=[[0, 0, 0, 0]], **said)
    assert opened(tmp_path, colour_2=[[0, 0.2, 0, 0]], **said)


def test_a_screened_card_whose_colour_is_added(tmp_path):
    assert not opened(tmp_path, picture=ringed(tmp_path, 0, 255), blend='screen', combine='add', colour_2=[[0, 0, 0, 0]])


def test_a_multiplying_card_white_at_its_border(tmp_path):
    assert not opened(tmp_path, picture=ringed(tmp_path, 255, 0), blend='multiply')
    assert opened(tmp_path, picture=ringed(tmp_path, 128, 0), blend='multiply')


def test_a_bending_card_is_not_judged(tmp_path):
    assert not opened(tmp_path, picture=ringed(tmp_path, 255, 255), distorts=True)


def test_a_card_never_drawn_is_not_open(tmp_path):
    from PIL import Image
    picture = ringed(tmp_path, 255, 255)
    assert not opened(tmp_path, picture=picture, alpha=[[0, 0], [1, 0]])
    # under the cut word the particle's alpha less twice what the picture's lacks of one is what is drawn, as the player draws it
    low = ringed(tmp_path, 255, 255, alpha=203)
    assert not opened(tmp_path, picture=low, alpha_cut=True, alpha=[[0, 0.1349]])
    assert opened(tmp_path, picture=picture, alpha_cut=True, alpha=[[0, 0.1349]])


def marks(tmp_path, name, size, boxes):
    """A clear picture with solid boxes."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures', exist_ok=True)
    img = Image.new('RGBA', size, (255, 255, 255, 0))
    for box in boxes:
        img.paste((255, 255, 255, 255), box)
    img.save(tmp_path / 'pictures' / name)
    return 'pictures/' + name


def test_a_sheet_takes_the_way_the_others_say(tmp_path):
    # four marks side by side, in a sheet of 1024 by 256: cut two by two their edges show, four across they do not
    file = marks(tmp_path, 'four.png', (1024, 256), [(x * 256 + 100, 10, x * 256 + 156, 246) for x in range(4)])
    def made_card(ways):
        e = {'picture': {'file': file, 'across': 2, 'down': 2, 'frames': 4}, 'sheet_of': 'four'}
        made.open_cards({'a': [e]}, str(tmp_path), grids={('four', 4): ways})
        return e
    e = made_card({(4, 1), (2, 2)})
    assert (e['picture']['across'], e['picture']['down'], e['picture']['frames'], 'open_card' in e, 'sheet_of' in e) == (4, 1, 4, False, False)
    e = made_card({(2, 2)})
    assert (e['picture']['across'], e['picture']['down'], e.get('open_card')) == (2, 2, True)
    whole = marks(tmp_path, 'eight.png', (512, 64), [(x * 64 + 20, 10, x * 64 + 44, 54) for x in range(8)])
    e = {'picture': {'file': whole, 'across': 8, 'down': 1, 'frames': 8}, 'sheet_of': 'eight'}
    made.open_cards({'a': [e]}, str(tmp_path), grids={('eight', 8): {(8, 1), (4, 2)}})
    assert (e['picture']['across'], e['picture']['down']) == (8, 1)


def test_a_rooted_card_stands_on_its_open_side(tmp_path):
    lower = marks(tmp_path, 'lower.png', (8, 8), [(2, 3, 6, 8)])
    two = marks(tmp_path, 'two.png', (8, 8), [(0, 3, 6, 8)])
    said = lambda file, y: opened(tmp_path, picture={'file': file, 'across': 1, 'down': 1}, pivot=[0, y, 0])
    assert not said(lower, 0.5)
    assert said(two, 0.5)
    assert said(lower, 0.25)
    assert said(lower, -0.5)


def test_a_wisp_is_not_an_edge(tmp_path):
    from PIL import Image
    os.makedirs(tmp_path / 'pictures', exist_ok=True)
    def said(name, points, alpha):
        img = Image.new('RGBA', (128, 128), (255, 255, 255, 0))
        for x in points:
            img.putpixel((x, 127), (255, 255, 255, alpha))
        img.save(tmp_path / 'pictures' / name)
        return opened(tmp_path, picture={'file': 'pictures/' + name, 'across': 1, 'down': 1})
    assert not said('wisp.png', range(20, 33), 45)       # 0.0045 of the border
    assert said('edge.png', range(128), 255)             # the whole lower border


def test_a_solid_card_the_lens_carries_is_a_tint_over_the_view(tmp_path):
    e = {'picture': ringed(tmp_path, 255, 255)}
    made.open_cards({'a': [dict(e, picture=dict(e['picture']))]}, str(tmp_path), lens={'a'})
    solid = {'picture': ringed(tmp_path, 255, 255)}
    made.open_cards({'a': [solid]}, str(tmp_path), lens={'a'})
    assert 'open_card' not in solid and opened(tmp_path, picture=ringed(tmp_path, 255, 255))


def screen(tmp_path, size, scale=(1, 1, 1), place=(0, 0, 0), picture=None, **more):
    """One screen card of `size` metres, its particle step scaled by `scale` and moved to `place` (centimetres): open or not."""
    e = dict(picture=picture or ringed(tmp_path, 255, 255), size=[*size, size[1]], **more)
    move = {'steps': [{'at': 0, 'to': 30, 'do': 'particle', 'handle': 1, 'file': 'a', 'draw_type': 1},
                      {'at': 0, 'to': 0, 'do': 'particle_scale', 'handle': 1, 'scale': list(scale)},
                      {'at': 0, 'to': 0, 'do': 'particle_move', 'handle': 1, 'pos': list(place)}]}
    made.open_cards({'a': [e]}, str(tmp_path), screens=made.screen_cards(move))
    return bool(e.get('open_card'))


def test_a_screen_cards_edge_outside_the_view_is_not_seen(tmp_path):
    """The view is 2 m tall and 3.56 wide at the card: a 4 x 2 m card has no edge in it, a 2 x 2 m card shows its sides."""
    assert not screen(tmp_path, (2, 2), scale=(2, 1.01, 1))
    assert screen(tmp_path, (2, 2))


def test_a_screen_card_rooted_outside_the_view_shows_only_the_edge_inside(tmp_path):
    """A picture full at its lower border alone, the card 7 x 1.5 m rooted (pivot) there: the root above the view, unseen; inside, seen."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures', exist_ok=True)
    img = Image.new('RGBA', (4, 4), (255, 255, 255, 0))
    img.paste((255, 255, 255, 255), (0, 3, 4, 4))
    img.save(tmp_path / 'pictures' / 'ramp.png')
    ramp = {'file': 'pictures/ramp.png', 'across': 1, 'down': 1}
    assert not screen(tmp_path, (7, 1.5), place=(0, 160, 0), picture=dict(ramp), pivot=[0, 0.5, 0])
    assert screen(tmp_path, (7, 1.5), place=(0, 10, 0), picture=dict(ramp), pivot=[0, 0.5, 0])


def test_a_screen_card_whose_turn_figures_are_all_nought_does_not_turn(tmp_path):
    """NIGHT SLASH's wind card says three turns of 0: it stands as placed, and its edges lie outside the view."""
    still = [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]]
    assert not screen(tmp_path, (7, 7), turn3=still)
    assert screen(tmp_path, (7, 7), turn3=[[0.0, 0.0], [0.0, 0.0], [90.0, 0.0]])
    assert screen(tmp_path, (7, 7), turn3=[[0.0, 1.0], [0.0, 0.0], [0.0, 0.0]])


def test_a_screen_card_with_no_placing_over_the_whole_view_is_not_open(tmp_path):
    e = {'picture': ringed(tmp_path, 255, 255), 'size': [4, 4, 4]}
    move = {'steps': [{'at': 0, 'to': 30, 'do': 'particle', 'handle': 1, 'file': 'a', 'draw_type': 2}]}
    assert made.screen_cards(move) == {'a': [((0, 0), (1, 1))]}
    made.open_cards({'a': [e]}, str(tmp_path), screens=made.screen_cards(move))
    assert 'open_card' not in e
    move['steps'].append({'at': 0, 'to': 0, 'do': 'particle_place', 'handle': 1, 'who': 1, 'node': 0, 'pos': [0, 0, 0]})
    assert made.screen_cards(move) == {}


def test_a_brilliant_diamond_screen_card_is_drawn_whole_too(tmp_path):
    """The game draws its screen cards as their files say them, as it does its world cards: an edge seen there is the game's own."""
    ramp = {'picture': ringed(tmp_path, 255, 255), 'size': [1, 1, 1]}
    left = {'picture': ringed(tmp_path, 255, 255), 'size': [1, 1, 1], 'unapplied': True}
    move = {'steps': [{'at': 0, 'to': 30, 'do': 'particle', 'handle': 1, 'file': 'a', 'draw_type': 1}]}
    made.open_cards({'a': [ramp, left]}, str(tmp_path), screens=made.screen_cards(move), unity=True)
    assert 'open_card' not in ramp and left.get('open_card')


def test_a_brilliant_diamond_world_card_is_drawn_whole_unless_something_of_its_picture_is_not_applied(tmp_path):
    plain = {'picture': ringed(tmp_path, 255, 255), 'size': [1, 1, 1]}
    left = {'picture': ringed(tmp_path, 255, 255), 'size': [1, 1, 1], 'unapplied': True}
    made.open_cards({'a': [plain, left]}, str(tmp_path), unity=True)
    assert 'open_card' not in plain and left.get('open_card') and 'unapplied' not in left


def test_a_cards_component_scale_shows_that_share_of_its_picture_about_the_middle():
    from PIL import Image
    from moves import bd_particles
    img = Image.new('RGBA', (10, 10), (0, 0, 0, 0))
    img.putpixel((4, 5), (255, 0, 0, 255))
    out = bd_particles.component_picture(img, 0.2, 0.2)
    assert out.size == (2, 2) and out.getpixel((0, 1)) == (255, 0, 0, 255)
    assert bd_particles.component_picture(img, -0.2, 0.2).getpixel((1, 1)) == (255, 0, 0, 255), 'below 0 it is mirrored'


def marked(at, size=(4, 4)):
    """A made-up picture, clear but for one red point at `at`."""
    from PIL import Image
    img = Image.new('RGBA', size, (0, 0, 0, 0))
    img.putpixel(at, (255, 0, 0, 255))
    return img


def reds(img):
    return sorted((x, y) for x in range(img.width) for y in range(img.height) if img.getpixel((x, y))[3])


def test_a_component_scale_above_one_repeats_the_picture_from_its_lower_left_corner():
    """ZAP CANNON's 2 x 2 and MEAN LOOK's 1.5: the card shows the picture that many times, as Unity lays it (from the lower left)."""
    from moves import bd_particles
    assert reds(bd_particles.component_picture(marked((1, 2)), 2, 1)) == [(1, 2), (5, 2)]
    out = bd_particles.component_picture(marked((0, 3)), 1.5, 2)
    assert out.size == (6, 8) and reds(out) == [(0, 3), (0, 7), (4, 3), (4, 7)]


def test_a_sheets_cells_take_the_component_scale_each_by_itself():
    from moves import bd_particles
    img = marked((0, 0), (8, 4))
    img.putpixel((4, 0), (255, 0, 0, 255))
    assert reds(bd_particles.component_picture(img, -1, 1, across=2)) == [(3, 0), (7, 0)]


def test_stretched_cards_and_meshes_take_the_component_scale_as_cards_do():
    from moves import bd_particles
    assert all(bd_particles.component_applies(mode, 0.0, 2.0, 1.0) for mode in (0, 1, 4))
    assert bd_particles.component_applies(0, 1.5708, 1.0, 1.0) and bd_particles.component_applies(0, -3.1416, 1.0, 1.0), 'a card turned by quarters'
    assert not bd_particles.component_applies(0, 0.3, 1.0, 1.0), 'another turn is not read'
    assert bd_particles.component_applies(4, 1.5708, 1.0, 1.0), 'a mesh is turned by quarters too (BUG-5e1a7c56: FLAME WHEEL\'s glow)'
    assert not bd_particles.component_applies(4, 0.3, 1.0, 1.0)
    assert not bd_particles.component_applies(1, 1.5708, 1.0, 1.0), 'a stretched card already takes its picture along its length'
    assert not bd_particles.component_applies(5, 0.0, 2.0, 1.0), 'an emitter that draws nothing has no picture to lay'


def test_a_light_table_read_past_its_end_is_wrapped_as_its_slot_says(tmp_path):
    """PAY DAY's coin reads its step table 0.9 further on, and the file wraps that table by mirroring: past the end it comes back
    down to the dark part, where the second colour (deep orange) shows. Held at the end it was the first colour everywhere."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    step = Image.new('RGBA', (256, 1), (0, 0, 0, 255))
    step.paste((253, 0, 0, 255), (144, 0, 256, 1))
    step.save(tmp_path / 'pictures' / 'lt.png')

    def read(wrap):
        one = {'file': 'pictures/lt.png', **({'wrap': [wrap, wrap]} if wrap else {})}
        got = made.light_picture(one, None, [0.9, 0.6], str(tmp_path))
        with Image.open(tmp_path / got['file']) as img:
            return [img.convert('RGB').getpixel((x, 0))[0] for x in (0, 25, 100, 170, 255)]

    # x + 0.9: 230, 255, 330, 400 and 485 of 255; mirrored 230, 255, 180, 110 and 25; repeated 230, 255, 74, 144 and 229
    assert read('mirror') == [253, 253, 253, 0, 0]
    assert read('clamp') == read(None) == [253, 253, 253, 253, 253]
    assert read('repeat') == [253, 253, 0, 253, 253]


def test_a_coloured_light_ramp_keeps_its_three_mixes(tmp_path):
    """BUG-5e1a7c35 (EARTH POWER's slabs): Brilliant Diamond's `fxpt_0_lt801_n` is a coloured ramp, dark rock lit red-brown and
    yellow, and the program reads it channel by channel. Such a light picture holds the three mixes, and what is added in alpha."""
    from PIL import Image
    ramp = Image.new('RGBA', (256, 1))
    ramp.putdata([(x, x // 2, x // 4, 255) for x in range(256)])
    ramp.save(tmp_path / 'ramp.png')
    Image.new('RGBA', (256, 1), (100, 0, 0, 255)).save(tmp_path / 'fxpt_cmn_lt001_m.png')
    got = made.light_picture({'file': 'ramp.png'}, {'file': 'fxpt_cmn_lt001_m.png'}, [0.0, 0.5], str(tmp_path))
    with Image.open(tmp_path / got['file']) as img:
        assert img.mode == 'RGBA' and img.getpixel((200, 0)) == (200, 100, 50, 50)
    assert got['coloured']
    # (a ramp of red alone is a number: as it was)
    Image.new('RGBA', (256, 1), (90, 0, 0, 255)).save(tmp_path / 'red.png')
    plain = made.light_picture({'file': 'red.png'}, None, [0.0, 0.5], str(tmp_path))
    with Image.open(tmp_path / plain['file']) as img:
        assert img.mode == 'RGB' and img.getpixel((200, 0)) == (90, 0, 0)
    assert 'coloured' not in plain


def test_earth_power_s_slab_takes_the_colour_of_its_ramp(tmp_path):
    """design/earth-power-ramp-1231.md (D-2368): the ramp's three values where the slab reads it (turned away, in the middle, facing
    the light) and the colour they make of the file's two, green over red 0.54, 0.69 and 1."""
    from PIL import Image
    points = [(103, 59, 63), (194, 156, 111), (255, 255, 255)]
    ramp = Image.new('RGBA', (256, 1), (255, 255, 255, 255))
    for x, value in zip((128, 160), points):
        ramp.putpixel((x, 0), (*value, 255))
    ramp.save(tmp_path / 'ramp.png')
    got = made.light_picture({'file': 'ramp.png'}, None, [0.5, 0.0], str(tmp_path))
    with Image.open(tmp_path / got['file']) as img:
        mixes = [img.convert('RGBA').getpixel((x, 0))[:3] for x in (0, 32, 128)]
    assert mixes == points
    first, second = (0.08, 0.08, 0.08), (2.8284, 1.1785, 0.0)
    colours = [[b + (a - b) * m / 255 for a, b, m in zip(first, second, mix)] for mix in mixes]
    for colour, said in zip(colours, [(1.72, 0.92, 0.02), (0.74, 0.51, 0.03), (0.08, 0.08, 0.08)]):
        assert colour == pytest.approx(said, abs=0.02)
    assert [round(c[1] / c[0], 2) for c in colours] == pytest.approx([0.54, 0.69, 1.0], abs=0.015)


def test_the_sounds_companion_record_draws_nothing():
    # 0x79 stands only beside a sound's cue, on its frame and track (18 of 18 in Let's Go's timelines): no picture, no place.
    move = {'steps': [{'do': 'sound', 'waves': ['made/sounds/lg-1.wav']}], 'unread': [{'code': '0x79', 'count': 1, 'frames': [58]}]}
    assert made.lacks(move, {}, {}) == []
    # It is a reading, so it is a kind of its own that can be switched off: then the move is held again.
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'sound_companion'}
        assert made.lacks(move, {}, {}) == ['unread 0x79']
    finally:
        made.lg_particles.ON = on


def test_a_models_config_starts_its_own_motion_where_the_state_names_it_at_that_frame():
    steps = [{'do': 'model', 'at': 25, 'to': 90, 'handle': 4, 'file': 'made_cap.gfbmdl'},
             {'do': 'model_clip', 'at': 44, 'to': 44, 'handle': 4, 'file': 'made_cap.gfbanmcfg'},
             {'do': 'model_state', 'at': 44, 'to': 44, 'handle': 4, 'state': 'made_cap'}]
    assert made.lacks({'steps': steps, 'unread': []}, {}, {'made_cap.gfbmdl': 'made/models/made_cap.glb'}) == []


def test_a_picture_the_emitters_program_squares_is_made_squared(tmp_path):
    """Let's Go's smoke programs take the picture times itself for both the colour mix and the alpha: a puff a fifth of the way in is
    a twenty-fifth. The one the shared picture's other wearers have stays as it was."""
    from PIL import Image
    from moves import lg_particles, lg_program
    text = ('TEX.F R1.xyz, fragment.attrib[2], handle(D0.x), 2D;\nADD.F32 R0.xyz, fragment.attrib[0], -fragment.attrib[1];\n'
            'MUL.F32 R2.xyz, R1, R1;\nMAD.F32 R1.xyz, R2, R0, fragment.attrib[1];\n')
    assert lg_program.squares(text)
    assert not lg_program.squares(text.replace('MUL.F32 R2.xyz, R1, R1;', 'MUL.F32 R2.xyz, R1, R0;'))
    assert not lg_program.squares(None) and 'squared' in lg_particles.ON
    os.makedirs(tmp_path / 'pictures')
    Image.new('RGBA', (2, 1), (128, 128, 128, 128)).save(tmp_path / 'pictures' / 'puff.png')
    puff = {'file': 'pictures/puff.png', 'across': 1, 'down': 1, 'frames': 1}
    files = {'f.ptcl': [{'name': 'a', 'squared': True, 'picture': dict(puff)}, {'name': 'b', 'picture': dict(puff)}]}
    made.lay(files, {}, str(tmp_path))
    a, b = files['f.ptcl']
    assert 'squared' not in a and b['picture']['file'] == 'pictures/puff.png'
    assert Image.open(tmp_path / a['picture']['file']).getpixel((0, 0)) == (64, 64, 64, 64)


def test_a_program_that_samples_by_a_swizzle_says_which_pictures_it_squares():
    """SWORDS DANCE's tongues: the flow streaks (read at `attrib[2].zwzw`) and the eight crowns are each taken times themselves,
    the first picture's alpha is not."""
    from moves import lg_program
    text = ('LDC.U64 D0.x, buf14[0];\nTEX.F R2, fragment.attrib[2], handle(D0.x), 2D;\nLDC.U64 D1.x, buf14[16];\n'
            'TEX.F R1.x, fragment.attrib[3], handle(D1.x), 2D;\nMUL.F32 R0.y, R1.x, R1.x;\nLDC.U64 D0.x, buf14[8];\n'
            'TEX.F R0.x, fragment.attrib[2].zwzw, handle(D0.x), 2D;\nMUL.F32 R0.x, R0, R0;\nMAD.F32 R0.x, R2.w, R0, R0.y;\n')
    words = {'_AlphaTexture0Channel': 0, '_AlphaTexture1Channel': 1, '_AlphaTexture2Channel': 1}
    assert lg_program.squared_slots(text, words) == [1, 2]
    assert lg_program.squared_slots(text.replace('MUL.F32 R0.y, R1.x, R1.x;', 'MUL.F32 R0.y, R1.x, R2.x;'), words) == [1]
    assert lg_program.squared_slots(None, words) == []


def test_a_worn_third_picture_is_squared_and_joined_colours_add_without_a_clip(tmp_path):
    """The crowns (third) and the streaks (second) are squared ahead of their alpha word; where the particle's colour is timed by
    the joined pictures plus the second colour, the program adds their colours with no clip (`sum`)."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q', 'r'):
        Image.new('RGBA', (2, 1), (128, 128, 128, 255)).save(tmp_path / 'pictures' / (name + '.png'))
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in 'pqr'}
    one = lambda name: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1}
    said = {'_ColorTexture1BlendType': 1, '_ColorTexture2BlendType': 1, '_AlphaTexture2BlendType': 1,
            '_AlphaTexture1Channel': 1, '_AlphaTexture2Channel': 1, '_ColorTexture1Channel': 1, '_ColorTexture2Channel': 1}

    def laid(**more):
        e = {'name': 'a', 'mesh': {}, 'said': dict(said), 'picture': {**one('p'), 'frames': 1, 'second': one('q'),
             'wrap': [['repeat', 'repeat']] * 2}, 'pictures': {1: one('q'), 2: {**one('r'), 'wrap': ['clamp', 'clamp']}}, **more}
        made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
        return e

    e = laid(combine='add', squared_slots=[1, 2])
    assert 'squared_slots' not in e
    for key in ('second', 'third'):
        worn = e['picture'][key]
        assert worn['colour_join'] == 'sum', key
        with Image.open(tmp_path / worn['file']) as img:
            assert img.convert('RGBA').getpixel((0, 0)) == (255, 255, 255, 64), key
    assert laid()['picture']['second']['colour_join'] == 'add'


def test_a_shifted_pictures_colour_is_squared_where_its_program_squares_it(tmp_path):
    """DARK PULSE's haze (BUG-5e1a7bfe): slot 0 only shifts where slot 1 is read, and the program takes slot 1 times itself. The shift's
    branch laid both as stored."""
    from PIL import Image
    (tmp_path / 'pictures').mkdir()
    Image.new('RGBA', (4, 4), (128, 128, 128, 128)).save(tmp_path / 'pictures' / 'flow.png')
    one = lambda: {'file': 'pictures/flow.png', 'across': 1, 'down': 1, 'frames': 1}
    # (the card as `merge` makes it, BUG-5e1a7c3e: `shifted` puts slot 1 in the card's picture and slot 0, the map, in its second;
    # laid by hand the other way round, this asked for the map to be squared)
    e = {'name': 'a', 'mesh': {}, 'shift': [0.05, 0.05], 'colour_squared': [1], 'picture': {**one(), 'second': one()}}
    made.lay({'f.ptcl': [e]}, {'f.ptcl': {}}, str(tmp_path))
    with Image.open(tmp_path / e['picture']['file']) as img:
        assert img.convert('RGBA').getpixel((0, 0)) == (64, 64, 64, 128)
    assert e['picture']['second']['file'] == 'pictures/flow.png', 'the shift is read as stored'


def test_a_card_laid_apart_adds_its_colours_without_a_clip_too(tmp_path):
    from PIL import Image
    files, before, manifest, infos = _sky(tmp_path)
    Image.new('RGBA', (8, 8), (255, 0, 0, 128)).save(tmp_path / 'pictures' / 'mask.png')
    before['f.ptcl'][0]['said'].update({'_AlphaTexture2BlendType': 0, '_ColorTexture2BlendType': 1})
    before['f.ptcl'][0]['pictures'][2] = {'file': 'pictures/mask.png', 'across': 1, 'down': 1}
    before['f.ptcl'][0]['combine'] = 'add'
    manifest['f/f.ptcl']['emitters'][0]['slots'].append(
        {'slot': 2, 'picture': 'mask', 'file': 'mask', 'across': 1, 'down': 1, 'cells': 1, 'frames': 1, 'wrap': ['clamp', 'clamp'], 'repeat': [1, 1]})
    made.apart(files, before, manifest, infos, str(tmp_path))
    assert files['f.ptcl'][0]['picture']['third']['colour_join'] == 'sum'


def _fin(repeat, file, middle=None, cells=1):
    """One mesh's slot and record: the picture drawn `repeat` times, the file's times 1.2 each way."""
    slot = {'slot': 0, 'picture': 'fin', 'file': file, 'across': 1, 'down': 1, 'cells': cells, 'frames': 1,
            'wrap': ['mirror', 'mirror'], 'repeat': repeat}
    record = {'name': 'a', 'mesh': {}, 'slide': [[1.2, 1.2, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0]]}
    if middle:
        record['middle'] = middle
    e, = made.merge({'steps': []}, {'f': [record]}, {'f': {'emitters': [{'name': 'a', 'slots': [slot]}]}})['files']['f']
    return e


def test_a_doubled_picture_keeps_the_files_times():
    """A whole picture the file draws twice is exported holding both copies: the file's times lie on it as they stand, and the
    doubled axis, mirrored once already, repeats."""
    e = _fin([1, 2], 'fin-1m')
    assert e['slide'][0][:2] == [1.2, 1.2] and e['picture']['wrap'] == [['mirror', 'repeat']]


def test_times_about_the_middle():
    """A mesh whose program lays its picture about the middle: the start of the reading is half of what the times add, in the
    exported picture's own measure; a sheet's is in one cell's measure (the program adds the cell after); a mesh laid from the
    corner and a sheet its slot repeats have none."""
    e = _fin([1, 2], 'fin-1m', middle=[True, False])
    assert e['slide_at'] == [[-0.1, -0.05], [0.0, 0.0]] and 'middle' not in e
    assert _fin([1, 1], 'fin', middle=[True, False], cells=8)['slide_at'] == [[-0.1, -0.1], [0.0, 0.0]]
    for other in (_fin([1, 2], 'fin-1m'), _fin([2, 1], 'fin', middle=[True, False], cells=4)):
        assert 'slide_at' not in other and 'middle' not in other


def _doubled_slot(k, stem):
    return {'slot': k, 'file': stem, 'across': 1, 'down': 1, 'cells': 1, 'frames': 1, 'wrap': ['mirror', 'mirror'], 'repeat': [1, 2]}


def test_a_bent_card_keeps_a_doubled_pictures_times():
    slots = [_doubled_slot(0, 'flow-1m'), _doubled_slot(1, 'disc-1m')]
    e = {'slide': [[1.2, 1.2, 0.0, 0.0], [1.0, 1.5, 0.0, 0.0]]}
    made.bent(e, slots[0], slots)
    assert [k[:2] for k in e['slide']] == [[1.2, 1.2], [1.0, 1.5]]
    assert e['picture']['wrap'] == [['mirror', 'repeat'], ['mirror', 'repeat']]


def test_a_shifted_card_keeps_a_doubled_pictures_times():
    """The first picture only shifts the second: the two change places, and each doubled one keeps its times."""
    slots = [_doubled_slot(0, 'flow-1m'), dict(_doubled_slot(1, 'smoke'), repeat=[2, 1])]
    e = {'slide': [[1.2, 1.2, 0.0, 0.0], [1.0, 1.5, 0.0, 0.0]]}
    made.shifted(e, slots[1], slots[0], slots)
    # (the second is not the doubled export: its repeat still multiplies)
    assert [k[:2] for k in e['slide']] == [[2.0, 1.5], [1.2, 1.2]]
    assert e['picture']['wrap'] == [['mirror', 'mirror'], ['mirror', 'repeat']]


def test_a_small_third_picture_gives_its_middle_row_to_what_is_added(tmp_path, monkeypatch):
    """`light_third` (a reading): ROCK SMASH and ROCK BLAST bind a 4 x 4 picture where the others bind the added ramp; its middle
    row times the second number is what is added, the move no longer held. A larger picture stays held, and so does this one with
    the switch off."""
    from PIL import Image

    from moves import bd_particles, lg_particles
    small = Image.new('RGBA', (4, 4), (0, 0, 0, 255))
    small.paste((200, 200, 200, 255), (0, 2, 4, 3))       # the row in the middle
    white = {'image': Image.new('RGBA', (256, 1), (255, 255, 255, 255)), 'wrap': 'clamp', 'name': 'ramp'}
    third = {'image': small, 'wrap': 'clamp', 'name': 'spot'}
    assert not bd_particles.picture_second((white, third))
    assert bd_particles.picture_second((white, dict(third, image=Image.new('RGBA', (64, 64)))))
    held = made.bd_light((white, third), [0.0, 0.5], str(tmp_path))
    with Image.open(tmp_path / held['file']) as img:
        assert img.convert('RGB').getpixel((10, 0))[1] == 100 and img.convert('RGB').getpixel((250, 0))[1] == 100
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'light_third'})
    assert bd_particles.picture_second((white, third))


def test_a_second_table_times_nothing_holds_no_emitter(tmp_path):
    """ROCK SMASH and ROCK TOMB: the key's second number is 0, and the second table is only ever added times it."""
    from PIL import Image
    from moves import bd_particles
    ramp = {'image': Image.new('RGBA', (256, 8)), 'wrap': 'clamp', 'name': 'fxpt_cmn_lt001_m'}
    own = {'image': Image.new('RGBA', (128, 128), (200, 200, 200, 255)), 'wrap': 'clamp', 'name': 'spot'}
    assert not bd_particles.picture_second((ramp, own), [0.0, 0.0])
    emitters = {'x': [{'draw': 'mesh', 'mesh': {}, 'lit': [0.0, 0.0], 'light_tables': (ramp, own)}]}
    made.bd_pictures(emitters, {}, str(tmp_path))
    e = emitters['x'][0]
    assert 'shine' not in e
    with Image.open(tmp_path / e['light']['file']) as img:
        assert img.convert('RGB').getpixel((200, 0))[1] == 0


def test_a_second_table_that_is_a_picture_is_laid_on_the_mesh_as_lets_gos_is(tmp_path, monkeypatch):
    """ROCK BLAST (a reading, as Let's Go's lit meshes whose twins hold the same numbers): a second table that is no ramp is
    added where the mesh's places say, its red times the key's second number, and is not read across as a ramp."""
    from PIL import Image
    from moves import bd_particles, lg_particles
    ramp = {'image': Image.new('RGBA', (256, 8)), 'wrap': 'clamp', 'name': 'fxpt_cmn_lt001_m'}
    own = {'image': Image.new('RGBA', (32, 32), (200, 0, 0, 255)), 'wrap': 'mirror', 'name': 'spot'}
    assert not bd_particles.picture_second((ramp, own), [0.3, 0.19])
    emitters = {'x': [{'draw': 'mesh', 'mesh': {}, 'lit': [0.3, 0.19], 'light_tables': (ramp, own)}]}
    made.bd_pictures(emitters, {}, str(tmp_path))
    e = emitters['x'][0]
    with Image.open(tmp_path / e['shine']['file']) as img:
        assert img.convert('RGB').getpixel((4, 4)) == (38, 38, 38)
    with Image.open(tmp_path / e['light']['file']) as img:
        assert img.convert('RGB').getpixel((200, 0))[1] == 0
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'light_shine'})
    assert bd_particles.picture_second((ramp, own), [0.3, 0.19])


def test_the_maker_runs_a_twice_drawn_card_to_its_end(tmp_path):
    from PIL import Image
    files, before, manifest, infos = _sky(tmp_path, places=[{'times': [0.1, 0.1], 'copies': [2, 2]}, {}])
    os.replace(tmp_path / 'pictures' / 'flow.png', tmp_path / 'pictures' / 'flow-mm.png')
    slots = manifest['f/f.ptcl']['emitters'][0]['slots']
    slots[0].update(file='flow-mm', picture='flow', repeat=[2, 2])
    for emitters in (files['f.ptcl'], before['f.ptcl']):
        emitters[0]['picture']['file'] = 'pictures/flow-mm.png'
    made.apart(files, before, manifest, infos, str(tmp_path))
    assert files['f.ptcl'][0]['places'][0] == {'times': [0.1, 0.1], 'copies': [2, 2]}
    one = {'name': 'a', 'blend': 'over', 'picture': {'file': 'pictures/flow-mm.png'}, 'places': [{'times': [0.1, 0.1]}, {}]}
    assert made._lay_one(one, {'slots': slots[:1]}) and one['places'] == [{'times': [0.1, 0.1], 'copies': [2, 2]}]


def test_a_components_quarter_turn_turns_each_cell_of_its_cards_picture():
    """Life Dew's hit is a sheet of four cells one under another, its component turned a quarter: we drew the streak lying, the
    game draws it standing. Which way the quarter goes is the reading the trail's turn already takes (the top row goes left)."""
    from PIL import Image
    from moves import bd_particles
    sheet = Image.new('L', (4, 4))
    sheet.putpixel((2, 0), 255)         # the top row of the upper cell
    sheet.putpixel((2, 2), 255)         # and of the lower
    out = bd_particles.component_picture(sheet, 1.0, 1.0, down=2, turn=1.570796)
    assert out.size == (2, 8)           # each cell stands, the sheet keeps its two cells
    assert [(x, y) for y in range(8) for x in range(2) if out.getpixel((x, y))] == [(0, 1), (0, 5)]
    assert bd_particles.component_picture(sheet, 1.0, 1.0, down=2, turn=0.0).tobytes() == sheet.tobytes()


def test_earthquakes_two_words_hold_no_move():
    move = {'unread': [{'code': '0x58', 'count': 1, 'frames': [20]}], 'steps': [{'do': 'particle', 'file': 'a'}]}
    assert made.lacks(move, {'a': [{'shape': 'points'}]}, {}) == []


def test_diamond_s_map_and_third_picture_are_saved_beside_the_first_with_their_wraps(tmp_path):
    from PIL import Image
    (tmp_path / 'made' / 'pictures').mkdir(parents=True)
    images = {n: Image.new('RGBA', (4, 4)) for n in ('face', 'flow_n-bend', 'grain')}
    files = {'a': [{'texture': 'face', 'map': ['flow_n-bend', True], 'third': ['grain', 0, 1, False],
                    'wraps': [['mirror', 'repeat'], ['repeat', 'repeat'], ['clamp', 'clamp']]}]}
    made.bd_pictures(files, images, str(tmp_path))
    picture = files['a'][0]['picture']
    assert picture['second']['linear'] is True and picture['third']['join'] == 'add' and 'colour_join' not in picture['third']
    assert len(picture['wrap']) == 3
    assert sorted(p.name for p in (tmp_path / 'made' / 'pictures').iterdir()) == ['bd-face.png', 'bd-flow_n-bend.png', 'bd-grain.png']
    assert not {'map', 'third', 'wraps'} & set(files['a'][0])


@pytest.mark.parametrize('number, code', [(58, '0xa6'), (65, '0x42'), (90, '0xa3'), (105, '0xa3'), (417, '0x0b')],
                         ids=['ice-beam', 'drill-peck', 'fissure', 'recover', 'nasty-plot'])
def test_a_move_held_by_one_unnamed_command_is_made_without_it(number, code):
    move = {'unread': [{'code': code, 'count': 1, 'frames': [0]}], 'steps': []}
    assert made.lacks(move, {}, {}) == ['unread ' + code]
    stood = made.STAND_INS.get(number, ())
    assert stood == (code,) and not made.lacks({**move, 'unread': [u for u in move['unread'] if u['code'] not in stood]}, {}, {})
    assert 150 not in made.STAND_INS, "SPLASH's command is the hop, not left out"


def test_splash_hops_three_times_where_its_one_unnamed_command_stands():
    move = {'unread': [{'code': '0x0b', 'count': 1, 'frames': [16]}], 'steps': []}
    made.hops(move, 150)
    assert not move['unread'] and not made.lacks(move, {}, {})
    ups = [(s['at'], s['to'], s['pos'][1]) for s in move['steps'] if s['do'] == 'move_pos']
    assert ups == [(16, 32, 80.0), (48, 64, 80.0), (80, 96, 80.0)]
    assert [s['to'] for s in move['steps'] if s['do'] == 'move_back'] == [48, 80, 112]
    assert [(s['at'], s['on']) for s in move['steps'] if s['do'] == 'float'] == [(16, 1), (112, 0)]
    other = {'unread': [{'code': '0x0b', 'count': 1, 'frames': [122]}], 'steps': []}
    made.hops(other, 417)
    assert other['unread'] and not other['steps'], "NASTY PLOT's frames show nothing done three times"


def camera(at, to, variant, pos, look, do='camera_to'):
    return {'at': at, 'to': to, 'do': do, 'handle': 0, 'pos': pos, 'look': look, 'variant': variant}


def test_every_move_is_watched_from_the_far_camera_of_each_pair():
    """The far camera of D-2062/D-2063 was the lower-numbered track in every film (design solar-beam-sky-design-1228.md, rule A): of
    each pair the lower number's records stay, every kind and every frame, and the higher's go."""
    steps = [camera(0, 0, 110, [200, 20, 450], [0, 80, 0]), camera(0, 0, 111, [200, 10, 300], [0, 40, 0]),
             camera(92, 145, 110, [200, 20, 450], [0, 280, 50]), camera(92, 145, 111, [300, -100, 450], [-30, 120, 50]),
             camera(190, 190, 112, [200, 200, 350], [0, 30, 0]), camera(190, 190, 113, [100, 100, 250], [0, 30, 0]),
             camera(190, 277, 112, [200, 60, 400], [0, 30, 0]), camera(190, 277, 113, [120, 40, 260], [0, 20, 0]),
             camera(300, 300, 112, [0, 0, 100], [0, 0, 0]), camera(300, 300, 113, [0, 0, 500], [0, 0, 0]),
             camera(300, 350, 112, [0, 0, 120], [0, 0, 0]), camera(300, 350, 113, [0, 0, 110], [0, 0, 0]),
             {'at': 30, 'to': 190, 'do': 'particle', 'handle': 0, 'file': 'a', 'variant': 110},
             {'at': 30, 'to': 190, 'do': 'particle', 'handle': 0, 'file': 'a', 'variant': 111}]
    for number in (76, 11, 35):      # SOLAR BEAM and two more of the fifty
        move = {'steps': list(steps)}
        made.far_cameras(move)
        kept = [(x['at'], x['to'], x['variant']) for x in move['steps'] if x['do'] == 'camera_to']
        assert kept == [(0, 0, 110), (92, 145, 110), (190, 190, 112), (190, 277, 112), (300, 300, 112), (300, 350, 112)], (number, kept)
        assert [x for x in move['steps'] if x['do'] == 'particle'] == [steps[-2]]


def _place(at, variant, node, pos, do='model_place', handle=20, to=None):
    return {'at': at, 'to': at if to is None else to, 'do': do, 'handle': handle, 'node': node, 'pos': pos, 'variant': variant}


def test_one_track_of_a_pair_plays_the_whole_move():
    """SOLAR BEAM played number 110 at its opening and 111 at its sky shot (rule A)."""
    steps = [camera(0, 0, 110, [200, 20, 500], [0, 80, 0]), camera(0, 0, 111, [200, 10, 300], [0, 40, 0]),
             camera(92, 145, 110, [200, 20, 450], [0, 280, 50]), camera(92, 145, 111, [300, -100, 450], [-30, 120, 50])]
    for at in (30, 92):
        for variant in (110, 111):
            steps += [_place(at, variant, 5, [0, 400, -50]), _place(at, variant, 0, [1, 1, 1], 'model_scale'),
                      _place(at, variant, 0, [0, 0, 0], 'model_move')]
    steps.append(_place(94, 112, 5, [0, 0, 1], 'model_place'))
    move = {'steps': list(steps)}
    made.far_cameras(move)
    assert not [x for x in move['steps'] if x['variant'] in (111, 113)]
    assert move['steps'] == [x for x in steps if x['variant'] in (110, 112)]


def test_a_move_with_a_one_target_track_plays_that_track_alone():
    """SURF gives its cut to the foe on three numbered tracks (10 at the foe, 13 between the two, 112 the battle's view raised);
    Let's Go's frames show 10, and ours played all three, the last standing (design surf-foam-shot-design-1230.md, rule T)."""
    ten = [camera(185, 185, 10, [350, 200, 500], [0, 60, 0]), _place(185, 10, 5, [0, 0, 400], 'particle_place', 15),
           _place(185, 10, 0, [0, 180, 0], 'particle_turn', 15), _place(185, 10, 0, [0, 0, 450], 'particle_place', 20)]
    others = [camera(185, 185, 13, [600, 250, 900], [0, 60, 100], 'camera_spot'), camera(185, 185, 112, [0, 50, 0], [0, 0, 0], 'camera_pos'),
              _place(185, 13, 0, [150, 150, 150], 'particle_scale', 15), _place(185, 13, 0, [0, 180, 0], 'particle_turn', 15),
              _place(92, 13, 0, [1, 1, 1], 'particle', 12, 171)]
    bare = {'at': 0, 'to': 0, 'do': 'camera_to', 'handle': 0, 'pos': [50, 60, 1200], 'look': [80, 35, 1000]}
    sides = [_place(185, 20, 5, [0, 1, 0], 'particle_place', 30), _place(185, 21, 5, [0, 2, 0], 'particle_place', 30)]
    move = {'steps': [bare] + ten + others + sides}
    made.far_cameras(move)
    assert move['steps'] == [bare] + ten + sides


def test_a_far_standing_place_goes_with_the_one_target_track():
    """ROCK SLIDE's build: 10, 13 and 113 at one frame and no 112."""
    steps = [camera(47, 47, 10, [150, 100, 450], [0, 60, 0]), camera(47, 47, 13, [20, 200, 450], [0, 60, 0], 'camera_spot'),
             camera(47, 47, 113, [0, 350, 700], [0, 60, 0], 'camera_spot')]
    move = {'steps': list(steps)}
    made.far_cameras(move)
    assert move['steps'] == steps[:1]
    pair = {'steps': [camera(47, 47, 112, [1, 1, 1], [0, 0, 0]), camera(47, 47, 113, [2, 2, 2], [0, 0, 0])]}
    made.far_cameras(pair)
    assert [s['variant'] for s in pair['steps']] == [112], 'with no one-target track the pair is picked as before'


def test_the_sky_shot_holds_the_ball_and_not_the_one_who_shoots():
    """SOLAR BEAM's sky shot (frame 92): the game shows open sky with the ball of light in it and no one who shoots."""
    steps = [camera(92, 145, 110, [200, 20, 450], [0, 280, 50]), camera(92, 145, 111, [300, -100, 450], [-30, 120, 50]),
             _place(92, 110, 5, [0, 400, -50], to=130), _place(92, 111, 6, [0, 300, -50], to=130)]
    move = {'steps': steps}
    made.far_cameras(move)
    shot = next(x for x in move['steps'] if x['do'] == 'camera_to')
    ball = min((x for x in move['steps'] if x['do'] == 'model_place'), key=lambda x: x['variant'])    # as the player takes it
    unit = lambda v: [c / math.hypot(*v) for c in v]
    ahead = unit([b - a for a, b in zip(shot['pos'], shot['look'])])
    right = unit([ahead[1] * 0 - ahead[2] * 1, ahead[2] * 0 - ahead[0] * 0, ahead[0] * 1 - ahead[1] * 0])
    up = [right[1] * ahead[2] - right[2] * ahead[1], right[2] * ahead[0] - right[0] * ahead[2], right[0] * ahead[1] - right[1] * ahead[0]]
    half = math.tan(math.radians(34.5 / 2))

    def seen(point):
        d = [b - a for a, b in zip(shot['pos'], point)]
        z = sum(a * b for a, b in zip(d, ahead))
        return [sum(a * b for a, b in zip(d, axis)) / z / half for axis in (right, up)]

    _, feet = seen([0, 0, 0])      # the point the camera is told from
    across, high = seen(ball['pos'])
    assert feet < -1.0, (feet, high)
    assert 0.2 < high < 0.4 and abs(across) / (16 / 9) < 0.2, (across, high)


def test_solar_beams_ball_stands_inside_its_sky_shots_picture():
    """SOLAR BEAM's climb (frame 92) has a camera and a ball's place for number 110 and for number 111. The maker keeps 111's camera
    (the far one, D-2063) and the player took 110's place, 100 units higher on another node: the ball stood over the picture's
    edge. Both places are told from the same height here, which is the kindest case; the lens is 34.5 degrees upright."""
    steps = [camera(92, 145, 110, [200, 20, 450], [0, 280, 50]), camera(92, 145, 111, [300, -100, 450], [-30, 120, 50]),
             _place(92, 110, 5, [0, 400, -50], to=130), _place(92, 111, 6, [0, 300, -50], to=130)]
    move = {'steps': steps}
    made.far_cameras(move)
    shot = next(x for x in move['steps'] if x['do'] == 'camera_to')
    ball = min((x for x in move['steps'] if x['do'] == 'model_place'), key=lambda x: x['variant'])    # as the player takes it
    axis, to_ball = [[a - b for a, b in zip(point, shot['pos'])] for point in (shot['look'], ball['pos'])]
    off = math.degrees(math.acos(sum(a * b for a, b in zip(axis, to_ball)) / math.hypot(*axis) / math.hypot(*to_ball)))
    assert off < 34.5 / 2, (ball, off)


def test_the_foes_pairs_places_are_not_moved_by_its_camera():
    """MEGAHORN at frame 86: the lower number's places stay, as seen right on METAPOD (BUG-5e1a7be8); the other number's go."""
    low = _place(86, 112, 5, [0, 0, 500], 'particle_place', 6)
    high = _place(86, 113, 0, [0, 240, 800], 'particle_place', 6)
    move = {'steps': [camera(86, 86, 112, [280, 80, 320], [0, 20, -50]), camera(86, 86, 113, [280, 300, 660], [-100, 240, 120]), low, high]}
    made.far_cameras(move)
    assert [x for x in move['steps'] if x['do'] == 'particle_place'] == [low]


def test_a_turned_standing_card_is_whole():
    move = {'steps': [{'do': 'particle', 'file': 'f'}], 'unread': []}
    card = {'draw': 'own', 'turn3': [[1.5708, 0.0], [1.5708, 0.0], [0.0, 0.0]], 'count': 1.0}
    assert made.lacks(move, {'f': [card]}, {}) == []


def test_a_sheet_of_quarter_circles_closes_each_about_its_outer_corner(tmp_path):
    """A 2x2 sheet drawn twice each way, mirrored, from an offset of (-0.5, 0.5) holds a quarter in each cell about that cell's own
    outer corner: each is mirrored about it into a whole ring at the card's middle (TAIL WHIP's thin circles round its stars)."""
    import math
    from PIL import Image
    sheet = Image.new('RGBA', (128, 128), (0, 0, 0, 0))
    for cx, cy, radius in ((0, 0, 30), (0, 1, 20), (1, 1, 28)):       # the upper right cell holds nothing
        ox, oy = cx * 127, cy * 127
        for step in range(400):
            a = step / 400 * math.pi / 2
            x, y = round(ox + (1 - 2 * cx) * radius * math.cos(a)), round(oy + (1 - 2 * cy) * radius * math.sin(a))
            sheet.putpixel((x, y), (255, 255, 255, 255))
    os.makedirs(tmp_path / 'made' / 'pictures')
    sheet.save(tmp_path / 'made' / 'pictures' / 'ring.png')

    def card():
        return {'name': 'add', 'blend': 'add', 'size': [1, 1, 1], 'open_card': True, 'places': [{'at': [-0.5, 0.5], 'copies': [2, 2]}, {}, {}],
                'picture': {'file': 'made/pictures/ring.png', 'across': 2, 'down': 2, 'frames': 1, 'linear': True}}

    told = {'slots': [{'slot': 0, 'across': 2, 'down': 2, 'cells': 4, 'wrap': ['mirror', 'mirror'], 'repeat': [2, 2], 'file': 'pictures/sheet'}]}
    e = card()
    assert made._close_sheet('set', e, told, str(tmp_path)) and 'places' not in e and 'open_card' not in e, e
    assert e['picture']['across'] == 2 and e['picture']['down'] == 2 and e['picture']['file'] != 'made/pictures/ring.png'
    closed = Image.open(tmp_path / e['picture']['file']).convert('RGBA').getchannel('A')
    assert closed.size == (256, 256)
    for cx, cy, radius in ((0, 0, 30), (0, 1, 20), (1, 1, 28)):
        cell = closed.crop((cx * 128, cy * 128, cx * 128 + 128, cy * 128 + 128))
        box = cell.getbbox()
        assert box == (64 - radius - 1, 64 - radius - 1, 64 + radius + 1, 64 + radius + 1), (cx, cy, box)
    assert closed.crop((128, 0, 256, 128)).getbbox() is None, 'the empty cell stays empty'
    for other in ({'repeat': [1, 1]}, {'wrap': ['repeat', 'repeat']}, {'across': 4, 'down': 1}):
        e = card()
        assert not made._close_sheet('set', e, {'slots': [dict(told['slots'][0], **other)]}, str(tmp_path)) and e == card()


def test_the_record_beside_three_sounds_cues_draws_nothing():
    # 0x77 stands only beside a sound's cue, on its frame and track, with the same six words (3 of 3 in Let's Go's timelines,
    # ROCK SLIDE's and DAZZLING GLEAM's among them): no picture, no place. Read so, it is of the sounds' companions' kind.
    move = {'steps': [{'do': 'sound', 'waves': ['made/sounds/lg-1.wav']}], 'unread': [{'code': '0x77', 'count': 1, 'frames': [53]}]}
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'sound_companion'}
        assert made.lacks(move, {}, {}) == ['unread 0x77']
    finally:
        made.lg_particles.ON = on


def test_a_sliding_meshes_third_picture_is_worn_by_its_own_wraps(tmp_path):
    """PSYCHIC's ball round the foe: its colour is the two cloud pictures and then a rainbow one, added. The third was dropped on
    every mesh whose pictures slide, so the ball showed thin streaks only and the body kept its own colour."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q', 'r'):
        Image.new('RGBA', (2, 1), (100, 100, 100, 100)).save(tmp_path / 'pictures' / (name + '.png'))
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in 'pqr'}
    one = lambda name, **more: dict({'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1}, **more)
    e = {'name': 'a', 'mesh': {}, 'said': {'_ColorTexture2BlendType': 1, '_AlphaTexture2BlendType': 0},
         'picture': {**one('p'), 'frames': 1, 'second': one('q'), 'wrap': [['repeat', 'repeat'], ['repeat', 'repeat']]},
         'pictures': {1: one('q'), 2: one('r', wrap=['mirror', 'clamp'])}}
    made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
    third = e['picture']['third']
    assert third['file'].endswith('.png') and third['colour_join'] == 'add' and 'join' not in third
    assert e['picture']['wrap'] == [['repeat', 'repeat'], ['repeat', 'repeat'], ['mirror', 'clamp']]


def test_a_sliding_meshes_third_picture_that_is_a_sheet_of_cells_is_worn(tmp_path):
    """SWORDS DANCE's hard upright tongues are a sheet of eight crowns, the third picture of the ring round its user. A sheet was
    skipped on every mesh, so only thin needles stood over a soft glow (BUG-5e1a7bb2)."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q', 'r'):
        Image.new('RGBA', (8, 16), (100, 100, 100, 100)).save(tmp_path / 'pictures' / (name + '.png'))
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in 'pqr'}
    one = lambda name, **more: dict({'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1}, **more)
    sheet = one('r', down=8, wrap=['clamp', 'clamp'])
    e = {'name': 'a', 'mesh': {}, 'said': {'_ColorTexture2BlendType': 1, '_AlphaTexture2BlendType': 1},
         'picture': {**one('p'), 'frames': 1, 'second': one('q'), 'wrap': [['repeat', 'clamp'], ['repeat', 'repeat']]},
         'pictures': {1: one('q'), 2: sheet}}
    made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
    third = e['picture']['third']
    assert (third['across'], third['down'], third['frames'], third['join']) == (1, 8, 8, 'add')


def test_a_worn_second_picture_takes_its_channel_words(tmp_path):
    """JUMP KICK's crown: the file says its second picture's alpha counts as one. The words were dropped for a picture a sliding
    mesh wears apart, so the crown was multiplied by the alpha of the whole sheet and only specks were left (BUG-5e1a7be5)."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q'):
        Image.new('RGBA', (8, 16), (100, 90, 80, 20)).save(tmp_path / 'pictures' / (name + '.png'))
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in 'pq'}
    one = lambda name: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1}
    for word, ends in ((2, '-o.png'), (0, 'q.png')):
        e = {'name': 'a', 'mesh': {}, 'said': {'_ColorTexture1BlendType': 0, '_AlphaTexture1Channel': word},
             'picture': {**one('p'), 'frames': 1, 'second': one('q'), 'wrap': [['repeat', 'clamp'], ['repeat', 'repeat']]},
             'pictures': {1: one('q')}}
        made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
        file = e['picture']['second']['file']
        assert file.endswith(ends), file
        with Image.open(tmp_path / file) as img:
            assert img.convert('RGBA').getpixel((0, 0)) == (100, 90, 80, 255 if word else 20)


def test_a_worn_sheet_says_its_own_cells():
    """The second picture of JUMP KICK's crown is a sheet of eight with its own table: it was read whole."""
    second = {'file': 'q', 'across': 1, 'down': 8, 'frames': 6}
    e = {'picture': {'file': 'p', 'across': 1, 'down': 8, 'frames': 6, 'second': second}}
    made.stepped(e, {1: [2, 3, 4, 5, 6, 7]})
    assert [round(at * 8 - 0.5) for _t, at in second['frames_at']] == [2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7]
    assert 'frames_at' not in e['picture']


def test_a_cut_alpha_shows_twice_what_the_particle_and_picture_pass_one():
    """The game's own program: saturate(2 (particle + picture - 1))."""
    from PIL import Image
    alpha = Image.new('L', (3, 1))
    alpha.putdata([255, 128, 100])
    e = {'alpha_cut': True, 'alpha': [[0.0, 0.75]]}
    out = made._drawn(None, None, None, alpha, e)
    assert list(out.getdata()) == [255, 128, 72]


def test_a_one_picture_card_whose_picture_slides_or_grows_takes_its_set():
    """A set that only slid the picture or grew it over the particle's life was dropped, and the card's picture stood still."""
    slot = {'slot': 0, 'file': 'p', 'wrap': ['clamp', 'clamp']}
    for said in ({'slide': [0.0, -0.01]}, {'times_step': [0.01, 0.0]}, {'turn': [0.1, 0.0, 0.0]}, {'chance': [1.0, 0.0]}):
        e = {'name': 'a', 'blend': 'add', 'picture': {'file': 'pictures/p.png'}, 'places': [dict(said), {}]}
        assert made._lay_one(e, {'slots': [slot]}) and e['places'] == [said], said
        e = {'name': 'a', 'blend': 'add', 'picture': {'file': 'pictures/p.png'}, 'places': [dict(said), {}]}
        assert not made._lay_one(e, {'slots': [dict(slot, repeat=[2, 1])]}), 'how it lies on a picture drawn twice is not read'


def test_the_special_attack_clip_asked_of_a_body_passes(monkeypatch):
    # Motion 12, the game's own name MOTION_ATK_TOKUSHU1: FLATTER's target flaps (2 s in the real game), MIRROR COAT's user.
    for who in (0, 1):
        move = {'steps': [{'do': 'motion', 'who': who, 'motion': 12, 'at': 7}], 'unread': []}
        assert made.lacks(move, {}, {}, {}) == [], who
        monkeypatch.setattr(made.lg_particles, 'ON', made.lg_particles.ON - {'motion_12'})
        assert made.lacks(move, {}, {}, {}) == ['step motion'], who
        monkeypatch.undo()


def test_a_settings_file_of_any_name_sent_with_the_models_own_state_says_nothing():
    steps = [{'do': 'model', 'handle': 1, 'at': 17, 'file': 'ew692_aura_fol.gfbmdl'},
             {'do': 'model_state', 'handle': 1, 'at': 17, 'state': 'ew692_aura_fol'},
             {'do': 'model_config', 'handle': 1, 'at': 17, 'file': 'anm/battlebg_obj_lb_floatobj_m'}]
    assert made.own_clip(steps[2], steps)
    assert not made.own_clip(steps[2], steps[:1] + steps[2:]), 'alone it still asks for another table'


def test_the_command_that_lifts_a_set_of_particles_is_read_by_its_height():
    """STEALTH ROCK's rocks, after they land: up by 50 over the command's frames."""
    import struct
    from types import SimpleNamespace
    from moves import lg
    def record(*words):
        params = b''.join(struct.pack('<f', w) if isinstance(w, float) else struct.pack('<I', w) for w in words)
        return SimpleNamespace(start=80, end=237, track=18, op=0x3b, params=params)
    assert lg.step(record(1, 0.0, 50.0, 0.0, 1, 1, 0)) == {'at': 80, 'to': 237, 'do': 'particle_drift', 'handle': 18, 'rise': 50.0}
    assert lg.step(record(2, 0.0, 5.0, 800.0, 1, 1, 0)) is None, "SURF's other form is not read"
    assert 446 not in made.STAND_INS


def test_jump_kicks_foot_on_a_small_foe_covers_as_much_of_the_picture_as_lets_gos():
    """BUG-5e1a7c64: on POLIWAG theirs is 0.70 of the picture's height along itself. Told 2.18 of the foe's height (D-2145's aim), ours
    came out 0.60, 1.8 of the foe: the foot is tipped and seen shortened, which the figure does not count. So it is told more."""
    foot = made.fitted({'steps': [{'do': 'model', 'file': 'ew026_foot_u.gfbmdl'}]})['steps'][0]
    on_screen = foot['of_body'] * (0.60 / 2.18)         # the share measured at 2.18
    assert on_screen == pytest.approx(0.70, abs=0.02)


def test_jump_kicks_foot_is_told_to_be_sized_by_its_foe():
    move = made.fitted({'steps': [{'do': 'model', 'file': 'ew026_foot_u.gfbmdl'}, {'do': 'model', 'file': 'other.gfbmdl'}]})
    assert move['steps'][0]['of_body'] == 2.6 and move['steps'][0]['tall'] == 1.66
    assert 'of_body' not in move['steps'][1]




def test_a_stage_light_is_read_as_showing_nothing_under_its_switch(monkeypatch):
    """RETALIATE's `EffBackGroundLightColor` (red, over frames 9 to 146): at the cut to the target the arena in the real game is
    about half as bright and not red, which is what the file's own black veil at alpha 0.5 gives; the light shows nothing."""
    from moves import lg_particles
    move = {'unread': [{'code': 'EffBackGroundLightColor', 'count': 2, 'frames': [9, 146]}], 'steps': []}
    assert made.lacks(move, {}, {}) == []
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'stage_light_unseen'})
    assert made.lacks(move, {}, {}) == ['unread EffBackGroundLightColor']


def test_a_pair_that_keeps_nothing_behind_with_no_alpha_test_is_a_cover():
    """DRAGON ASCENT's sky (ew620_bg_space: source alpha, nothing of what is behind, no alpha test, no depth write): the colour
    times its alpha takes the place of what is behind, among the blended parts and writing no depth."""
    from moves import bd_particles
    from test_move_particles import system
    def of(**material):
        return bd_particles.emitter('made', system(), material=dict(_SrcColor=5, _DestColor=0, _BlendOpColor=0, _ZWrite=0, **material))
    cover = of(_AlphaTest=0, _AlphaRef=0)
    assert (cover['blend'], cover.get('cover')) == ('over', True) and not cover.get('solid') and 'alpha_ref' not in cover
    assert 'blend pair' not in cover.get('unread', ())
    tested = of(_AlphaTest=7, _AlphaRef=0.5)
    assert (tested.get('solid'), tested.get('alpha_ref')) == (True, 0.5) and 'cover' not in tested
    assert 'blend pair' in of(_AlphaTest=7, _AlphaRef=0).get('unread', ())
    assert 'cover' in made.DRAWN and 'cover' in made.ASKS


def test_a_trail_width_between_two_constants_is_read_with_its_share():
    """ELECTRO BALL's tails (ew486 thunder_tail): 0.75 and 0.5, each particle's own for its whole life (a reading)."""
    from moves import bd_particles
    def of(width):
        e = {'unread': set()}
        bd_particles.trail_said(e, {'mode': 0, 'ratio': 1.0, 'lifetime': {'minMaxState': 0, 'scalar': 0.5}, 'widthOverTrail': width})
        return e
    e = of({'minMaxState': 3, 'scalar': 0.75, 'minScalar': 0.5})
    assert not e['unread'] and (e['trail']['width'], e['trail']['width_random']) == (0.75, 0.3333)
    assert 'trail' in of({'minMaxState': 1, 'scalar': 1.0})['unread']
    assert 'width_random' not in of({'minMaxState': 0, 'scalar': 1.0})['trail']


def test_a_ribbon_through_the_particles_is_read():
    """METAL BURST's line (ew368 rock_fly02_mod): Unity's trail mode 1, one ribbon through the emitter's particles."""
    from moves import bd_particles
    def of(**more):
        e = {'unread': set()}
        bd_particles.trail_said(e, dict({'mode': 1, 'ribbonCount': 1, 'lifetime': {'minMaxState': 0, 'scalar': 1.0},
                                         'widthOverTrail': {'minMaxState': 0, 'scalar': 1.0}, 'inheritParticleColor': 1}, **more))
        return e
    e = of()
    assert not e['unread'] and (e['trail']['join'], e['trail']['width'], e['trail']['inherit']) == ('particles', 1.0, True)
    for more in ({'ribbonCount': 2}, {'splitSubEmitterRibbons': 1}, {'attachRibbonsToTransform': 1}):
        assert 'trail' in of(**more)['unread'], more


def test_a_smokes_tone_is_read_under_its_switch(monkeypatch):
    """DRAGON HAMMER's smoke (ew692 real_smoke, keys 20, 10, 0, no depth test): the picture's red, times y, held to one, picks
    between the two colours: a hard border (the real frames)."""
    from moves import bd_particles, lg_particles
    word = 'combiner zoffset_smoke_alphamask'
    def of(keys=(20, 10, 0), ztest=0, through=True):
        e, unread = ({'through': True} if through else {}), {word}
        floats = {'_keywords': {'_COMBINER_ZOFFSET_SMOKE_ALPHAMASK'}, '_dissolve_keys': [tuple(keys) + (0.0,)], '_ZTest': ztest, '_ColorTextureExpression': 2}
        bd_particles.tone_bd(e, floats, unread, {'colour_2': [[0.0, 0.76, 0.57, 0.42]]})
        return e, unread
    e, unread = of()
    assert (e['tone'], e['combine'], e['mix'], 'colour_2' in e, unread) == (10.0, 'mix', True, True, set())
    assert of(ztest=4, through=False)[1] == {word}, 'a depth offset over a depth test is not drawn'
    # the third key is written by the vertex program and read by no fragment program (the game's compiled variants, a[0xe8])
    assert of(keys=(0, 1, 1))[0]['tone'] == 1.0, 'DRACO METEOR (ew434)'
    assert of(keys=(20, 10, 0))[0]['tone'] == 10.0 and of(keys=(20, 1, 15.48), ztest=0)[0]['tone'] == 1.0, 'ew021, ew438'
    assert of(keys=(20, 1, 15.48), ztest=4, through=False)[1] == {word}, 'its x is still a depth figure over a depth test'
    assert of(keys=(0, 1, 0), ztest=4, through=False)[0]['tone'] == 1.0
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'smoke_tone'})
    assert of()[1] == {word}
    assert 'tone' in made.DRAWN and 'tone' in made.ASKS


def test_a_lit_mesh_with_a_normal_map_is_read_under_its_switch(monkeypatch):
    """DRACO METEOR's rocks (`lightparam01_mulvertexcol_norml`): lit by the two tables, the normal bent by the first picture, and
    the brightness picture kept to the outline (the real frames: a pale band there, none on the broad face)."""
    from moves import bd_particles, lg_particles
    word = 'combiner lightparam01_mulvertexcol_norml'
    def of(draw='mesh'):
        e, unread = {'draw': draw}, {word}
        floats = {'_keywords': {'_COMBINER_LIGHTPARAM01_MULVERTEXCOL_NORML'}, '_dissolve_keys': [(0.46, 0.99, 0.0, 0.19)], '_fresnel': [0.0, 1.0]}
        bd_particles.light_bd(e, floats, unread, {'colour_2': [[0.0, 0.17, 0.17, 0.17]]})
        return e, unread
    e, unread = of()
    assert (e['lit'], e['rim'], e['normal'], e['linear'], unread) == ([0.46, 0.99], [0.0, 1.0], True, True, set())
    assert of('card')[1] == {word}
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'light_norml'})
    assert of()[1] == {word}
    assert 'normal' in made.DRAWN and 'rim' in made.DRAWN


def test_a_dissolve_passes_the_gate_only_under_its_switch(monkeypatch):
    """BUG-c6de142b: a dissolve's record is played where the game's sum is switched on; without it, and with no keys for the
    stand-in, the combiner still holds its move."""
    from moves import bd_particles, lg_particles, made
    from test_move_particles import ramp, system
    colours = {'enabled': True, 'color0': ramp((1, 0, 0), (1, 0, 0)), 'color1': ramp((0, 0, 1), (0, 0, 1))}
    words = {'_ColorTextureExpression': 1.0, '_keywords': {'_COMBINER_DISSOLVE_TEX01_COL_MULTI', '_COMBINERANIM0'}}
    held = lambda keys: made.lacks({'unread': [], 'steps': [{'do': 'particle', 'file': 'f'}]}, {'f': [bd_particles.emitter('made', system(CustomDataModule=colours), {**words, **keys})]}, {})
    assert held({'_dissolve_keys': [(0.9, 1.84, 1.0, 0.0)]}) == []
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'dissolve'})
    assert held({}) != []


def test_an_emitter_whose_program_reads_no_third_picture_wears_none():
    e = {'no_third': True, 'picture': {'file': 'pictures/a.png', 'second': {'file': 'pictures/b.png'}, 'third': {'file': 'pictures/c.png'},
                                      'wrap': [['repeat', 'repeat']] * 3}, 'pictures': {2: {'file': 'pictures/c.png'}}}
    made.wear_read(e, e['pictures'])
    assert 'third' not in e['picture'] and len(e['picture']['wrap']) == 2 and 2 not in e['pictures'] and 'no_third' not in e


def test_a_squared_parts_worn_picture_is_squared_ahead_of_its_word(tmp_path):
    """A program that takes its pictures times themselves does so for the worn second picture too, before the file's "one less" word:
    half comes out three quarters, not half."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q'):
        Image.new('RGBA', (8, 16), (128, 128, 128, 255)).save(tmp_path / 'pictures' / (name + '.png'))
    infos = {name: {'map': (2, 3, 4, 5), 'fmt': 0x1c06} for name in 'pq'}
    one = lambda name: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1}
    e = {'name': 'a', 'mesh': {}, 'squared': True, 'colour_squared': [1], 'said': {'_ColorTexture1BlendType': 0, '_AlphaTexture1Channel': 4},
         'picture': {**one('p'), 'frames': 1, 'second': one('q'), 'wrap': [['repeat', 'clamp'], ['repeat', 'repeat']]},
         'pictures': {1: one('q')}}
    made.lay({'f.ptcl': [e]}, {'f.ptcl': infos}, str(tmp_path))
    with Image.open(tmp_path / e['picture']['second']['file']) as img:
        assert abs(img.convert('RGBA').getpixel((0, 0))[3] - 191) <= 1, e['picture']['second']['file']


def _sheet_block(kind, among, count=0, first=0):
    """A made-up emitter block whose first picture is a sheet of four cells across that plays no table."""
    b = bytearray(0xb00)
    struct.pack_into('<Q', b, lg_particle.SLOT_ID, 7)
    struct.pack_into('<f', b, lg_particle.SLOT_PATTERN, count)
    struct.pack_into('<f', b, lg_particle.SLOT_PATTERN + 8, among)
    struct.pack_into('<I', b, lg_particle.SLOT_PATTERN + 0x10, first)
    struct.pack_into('<2f', b, lg_particle.SLOT_CELLS, 4, 1)
    b[0xa50] = kind
    return bytes(b)


def test_a_worn_sheet_plays_by_its_own_words():
    """BUG-5e1a7c59, D-2360 A (WRAP's yellow bands frozen on the mask's cell): a second picture of more than one cell is told how
    its own slot says it runs; FIRE BLAST's three parts, kind 0, stay on their first cell."""
    def second(kind, count=0, among=0, table=(), every=0.0):
        b = bytearray(0xb00)
        at = lg_particle.SLOT_PATTERN + lg_particle.SLOT_PATTERN_STEP
        struct.pack_into('<Q', b, lg_particle.SLOT_ID + lg_particle.SLOT_ID_STEP, 7)
        struct.pack_into('<3f', b, at, count, every, among)
        struct.pack_into('<%dI' % len(table), b, at + 0x10, *table)
        struct.pack_into('<2f', b, lg_particle.SLOT_CELLS + lg_particle.SLOT_CELLS_STEP, 8, 1)
        b[lg_particle.SLOT_REPEAT - 4 + lg_particle.SLOT_REPEAT_STEP] = kind
        slot = lg_particle.slot_of(bytes(b), 1, {7: 'q'}, {'q': {'w': 128, 'h': 16}})
        e = {'picture': {'file': 'pictures/p.png', 'second': {'file': 'pictures/q.png', 'across': 8, 'down': 1, 'frames': max(count, 1)}}}
        made.worn_says(e, {1: slot.get('worn')})
        return e['picture']['second']

    def cell(picture, share):
        return int([v for t, v in picture['frames_at'] if t <= share][-1] * 8)
    assert cell(second(1, 8, table=range(8)), 0.45) == 3
    assert cell(second(1, 5, table=(2, 3, 4, 5, 6)), 0.5) == 4, 'a table that ends short of the sheet'
    held = second(0, 2, table=(0, 0))
    assert (held['play'], held['first']) == ('held', 0)
    assert (second(4, 0, among=4)['play'], second(4, 0, among=4)['among']) == ('random', 4)
    assert (second(2, 8, table=range(8), every=3.0)['play'], second(3, 8, table=range(8), every=3.0)['play']) == ('clamp', 'loop')


def test_a_shifted_meshs_pictures_are_laid_as_any_meshs():
    """BUG-5e1a7bfe, D-2360 B (DARK PULSE's pink cloud always over the head): a mesh whose first picture only shifts the second
    lost each picture's start, chance and middle; they go with their pictures as the two change places."""
    slots = [{'slot': k, 'file': f, 'wrap': ['repeat', 'repeat'], 'across': 1, 'down': 1, 'frames': 1} for k, f in enumerate(('map', 'seen'))]
    places = [{'at': [0.2, 0.0], 'chance': [0.0, 0.0]}, {'at': [0.0, 0.4], 'chance': [1.0, 1.0]}]
    record = lambda: {'mesh': {}, 'slide': [[2.0, 1.0, 0.1, 0.0], [1.0, 3.0, 0.0, 0.2]], 'places': copy.deepcopy(places), 'middle': [True, True]}
    plain, shift = dict(record(), picture={'file': 'pictures/map.png'}), record()
    made.wear(plain, slots)
    made.shifted(shift, slots[1], slots[0], slots)
    for key in ('slide_at', 'slide_chance', 'slide'):
        assert shift[key] == plain[key][::-1], key
    assert shift['slide_chance'] == [[1.0, 1.0], [0.0, 0.0]]


def test_a_worn_sheet_lent_by_another_file_is_told_its_words_too(monkeypatch):
    """BUG-5e1a7c59: WRAP's second ring wears a sheet its own particle file only names by number."""
    def read(data, names=None):
        slot = {'slot': 1, 'worn': ['held', 3]}
        return {'emitters': [{'unnamed': [(1, 5)], 'slots': [slot] if names and 5 in names else []}]}
    monkeypatch.setattr(lg_particle, 'read', read)
    assert made.worn_slots(b'', read(b'')) == {0: {1: ['held', 3]}}


def test_a_sheet_that_plays_no_table_shows_the_cell_its_file_says():
    """BUG-5e1a7c42 (the flying fist of FIRE PUNCH and ICE PUNCH an empty outline): a sheet with no play showed any of its cells."""
    of = lambda *a: lg_particle.slot_of(_sheet_block(*a), 0, {7: 'p'}, {'p': {'w': 64, 'h': 16}}).get('rest')
    assert [of(4, n) for n in (1, 2, 4)] == [['held', 0], ['random', 2], ['random', 4]]
    assert of(0, 0) == ['held', 0], 'no play at all: the first cell'
    assert of(1, 0, 1, 2) == ['held', 2], 'the table run once, of one entry: that cell'
    assert of(2, 0, 1, 3) == ['held', 3], 'a clamped table of one entry: that cell'
    assert of(4, 0) == ['held', 0], 'chance among none: the first cell (a reading)'
    assert of(3, 0, 4) is None and of(2, 0, 4) is None, 'the loops are not read'
    records = {'made.ptcl': [{'name': 'a', 'size': [5, 5, 5]}, {'name': 'b', 'size': [5, 5, 5]}]}
    slot = {'slot': 0, 'picture': 'p', 'file': 'p', 'across': 4, 'down': 1, 'cells': 4, 'frames': 1}
    manifest = {'made/made.ptcl': {'emitters': [{'name': 'a', 'slots': [dict(slot, rest=['held', 0])]},
                                                {'name': 'b', 'slots': [dict(slot, rest=['random', 2])]}]}}
    move = {'steps': [{'at': 0, 'to': 9, 'do': 'particle', 'handle': 1, 'file': 'made.ptcl'}], 'end': 60}
    a, b = made.merge(move, records, manifest)['files']['made.ptcl']
    assert (a['picture']['play'], a['picture']['first']) == ('held', 0)
    assert (b['picture']['play'], b['picture']['among']) == ('random', 2)


def test_the_punches_flying_fist_is_the_solid_one():
    """ew007_punch's and ew008_punch's own emitter `punch`: a sheet of four (two solid, its knuckle lines, the bare outline)."""
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        pytest.skip('the Let\'s Go files are not named (FIRERED_LETSGO_ROMFS)')
    for move, name, cell in (('ew007', b'punch', 0), ('ew008', b'punch', 0), ('ew007', b'hit_mark', 2)):
        data = open(os.path.join(romfs, 'bin', 'battle', 'waza', 'particle', move, move + ('_punch.ptcl' if name == b'punch' else '_hit.ptcl')), 'rb').read()
        flat = lg_particle.flatten(lg_particle.walk(data, 0x40))
        blocks = [data[s['data']:s['data'] + 0xb00] for s in flat if s['tag'] == 'EMTR']
        punch = next(b for b in blocks if b[0x10:0x50].split(b'\0')[0] == name)
        ident = struct.unpack_from('<Q', punch, lg_particle.SLOT_ID)[0]
        slot = lg_particle.slot_of(punch, 0, {ident: 'sheet'}, {'sheet': {'w': 256, 'h': 256}})
        assert slot['rest'] == ['held', cell], (move, name)


def test_surfs_water_sheets_do_not_turn():
    """BUG-5e1a7c43 (SURF's water a bare lower third and a wall): move 57's `pri_wave*` sheets file a spin of 3 degrees a frame
    about x with all three axis switches off, so they take no turn and lie level over the field."""
    from moves import lg_particles
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        pytest.skip('the Let\'s Go files are not named (FIRERED_LETSGO_ROMFS)')
    seen = []
    for part in (2, 3, 4, 5):
        path = os.path.join(romfs, 'bin', 'battle', 'waza', 'particle', 'ew057', 'ew057_base_wave%02d.ptcl' % part)
        for e in lg_particles.read(open(path, 'rb').read()):
            if e['name'].startswith('pri_'):
                seen.append(e['name'])
                assert not {'spin', 'spin_random', 'spin_across'} & set(e), (e['name'], {k: e[k] for k in e if 'spin' in k})
    assert len(seen) == 7, seen


# Two forms of a program that squares a picture's colour and SQUARED does not see (BUG-5e1a7c3e), as two emitters hold them.
WHOLE_READ = ('LDC.U64 D1.x, buf14[8];\nTEX.F R1, fragment.attrib[2].zwzw, handle(D1.x), 2D;\nLDC.U64 D0.x, buf14[0];\n'       # ew009_hit kona_plus02
              'TEX.F R0, fragment.attrib[2], handle(D0.x), 2D;\nMUL.F32 R0.w, R0, R1;\nMUL.F32 R0.xyz, R0, R0;\nMUL.F32 R1.xyz, R1, R1;\n')
READ_BETWEEN = ('LDC.U64 D0.x, buf14[0];\nLDC.U64 D1.x, buf14[8];\nTEX.F R1.xyz, fragment.attrib[2], handle(D0.x), 2D;\n'        # ew008_hit kona_plus02
                'TEX.F R0, fragment.attrib[2].zwzw, handle(D1.x), 2D;\nMUL.F32 R1.xyz, R1, R1;\nMUL.F32 R0.w, R1.x, R0;\n')


def test_a_program_says_whose_colour_it_takes_times_itself():
    from moves import lg_program
    assert lg_program.colour_squared_slots(WHOLE_READ) == [0, 1]
    assert lg_program.colour_squared_slots(READ_BETWEEN) == [0]
    assert lg_program.colour_squared_slots(READ_BETWEEN.replace('MUL.F32 R1.xyz, R1, R1;', 'MUL.F32 R1.xyz, R1, R0;')) == []
    assert lg_program.colour_squared_slots(None) == []


def test_a_picture_whose_colour_the_program_squares_keeps_its_alpha(tmp_path):
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q'):
        Image.new('RGBA', (2, 1), (128, 128, 128, 128)).save(tmp_path / 'pictures' / (name + '.png'))
    one = lambda name: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1, 'frames': 1}
    files = {'f.ptcl': [{'name': 'a', 'colour_squared': [0], 'picture': one('p')}, {'name': 'b', 'picture': one('q')}]}
    made.lay(files, {}, str(tmp_path))
    a, b = files['f.ptcl']
    assert 'colour_squared' not in a and b['picture']['file'] == 'pictures/q.png'
    assert Image.open(tmp_path / a['picture']['file']).convert('RGBA').getpixel((0, 0)) == (64, 64, 64, 128)


def test_a_second_picture_is_squared_only_where_its_own_program_squares_it(tmp_path):
    """Where the program squares the first picture and only reads the second, the second stays as it is."""
    from PIL import Image
    os.makedirs(tmp_path / 'pictures')
    for name in ('p', 'q'):
        Image.new('RGBA', (2, 1), (128, 128, 128, 128)).save(tmp_path / 'pictures' / (name + '.png'))
    one = lambda name: {'file': 'pictures/%s.png' % name, 'across': 1, 'down': 1, 'frames': 1, 'wrap': ['repeat', 'repeat']}

    def lay(**flags):
        e = dict({'name': 'a', 'mesh': {}, 'picture': dict(one('p'), second=one('q')), 'pictures': {1: one('q')},
                  'said': {'_ColorTexture1BlendType': 1}}, **flags)
        made.lay({'f.ptcl': [e]}, {}, str(tmp_path))
        return Image.open(tmp_path / e['picture']['second']['file']).convert('RGBA').getpixel((0, 0))

    assert lay(squared=True) == (128, 128, 128, 128)
    assert lay(colour_squared=[1]) == (64, 64, 64, 128)


def test_a_far_ground_row_goes_with_its_higher_track():
    """MEGAHORN at frame 86 (BUG-5e1a7c1a, D-2148): track 113's row on node 0 stood farther than track 112's on node 5 and was kept; Let's
    Go's film shows the lower track. A later 112 row with no partner stands."""
    low, lone = camera(86, 86, 112, [280, 80, 320], [0, 20, -50]), camera(120, 130, 112, [200, 60, 400], [0, 30, 0])
    high = camera(86, 86, 113, [280, 300, 660], [-100, 240, 120])
    low['node'], high['node'], lone['node'] = 5, 0, 5
    move = {'steps': [low, high, lone]}
    made.far_cameras(move)
    assert move['steps'] == [low, lone]


def test_a_row_with_a_lens_or_sized_by_its_body_is_left_as_the_file_has_it():
    lens, sized = camera(10, 20, 112, [200, 20, 450], [0, 30, 0]), camera(10, 20, 110, [100, 20, 250], [0, 30, 0])
    lens['fov'], sized['by_size'] = 30, 1
    only_high = camera(40, 50, 113, [300, 100, 500], [0, 0, 0])
    only_high['fov'] = 33
    for steps in ([lens], [sized], [only_high]):
        move = {'steps': [dict(s) for s in steps]}
        made.far_cameras(move)
        assert move['steps'] == steps
    move = {'steps': [dict(lens), camera(10, 20, 113, [280, 300, 660], [0, 0, 0])]}
    made.far_cameras(move)
    assert move['steps'] == [lens]


def test_a_looping_sheet_runs_its_table_by_the_files_frames_a_cell():
    """PatternAnimType 2 (each entry Frequency frames, then the last held) and 3 (round and round, from a chance start where
    0xa57 is on): today the table runs once over the whole life."""
    def of(kind, frequency, start):
        b = bytearray(_sheet_block(kind, 0, 4))
        struct.pack_into('<4I', b, lg_particle.SLOT_PATTERN + 0x10, 0, 1, 2, 3)
        struct.pack_into('<f', b, lg_particle.SLOT_PATTERN + 4, frequency)
        b[0xa57] = start
        return lg_particle.slot_of(bytes(b), 0, {7: 'p'}, {'p': {'w': 64, 'h': 16}}).get('anim')
    assert of(2, 2.0, 0) == ['clamp', 2]
    assert of(3, 4.0, 1) == ['loop', 4, 1]
    assert of(1, 4.0, 0) is None, 'the table once over the life stands'
    records = {'made.ptcl': [{'name': 'a', 'size': [5, 5, 5]}]}
    slot = {'slot': 0, 'picture': 'p', 'file': 'p', 'across': 4, 'down': 1, 'cells': 4, 'frames': 4}
    move = {'steps': [{'at': 0, 'to': 9, 'do': 'particle', 'handle': 1, 'file': 'made.ptcl'}], 'end': 60}
    manifest = {'made/made.ptcl': {'emitters': [{'name': 'a', 'slots': [dict(slot, anim=['loop', 4, 1])]}]}}
    a = made.merge(move, records, manifest)['files']['made.ptcl'][0]
    assert (a['picture']['play'], a['picture']['every'], a['picture']['first_random']) == ('loop', 4, [0.0, 1.0])


def _two_sheets(tmp_path, strip, second=8):
    """A made-up move of one card or strip whose two pictures are sheets 8 by 1 that loop, 4 frames a cell, from a cell by chance."""
    from PIL import Image
    files, before, manifest, infos = _sky(tmp_path, places=[{}, {}, {}])
    for name, cells in (('flow', 8), ('shut', second)):
        Image.new('RGBA', (8 * cells, 8), (255, 255, 255, 255)).save(tmp_path / 'pictures' / ('%s.png' % name))
    slots = manifest['f/f.ptcl']['emitters'][0]['slots']
    slots[0].update(across=8, cells=8, frames=8, anim=['loop', 4, 1])
    if second > 1:
        slots[1].update(across=second, cells=second, frames=second, anim=['loop', 4, 1])
    for records in (files, before):
        e = records['f.ptcl'][0]
        e['picture'].update(across=8, frames=8, play='loop', every=4, first_random=[0.0, 1.0])
        e.pop('open_card', None)
        if strip:
            e['trail'] = {'life': 1.0, 'width': 1.0}
    before['f.ptcl'][0]['said']['_AlphaTexture1BlendType'] = 1
    before['f.ptcl'][0]['pictures'][1]['across'] = second
    return copy.deepcopy(before), before, manifest, infos      # (`lay` reads each picture's words from the record)


def _worn_apart(tmp_path, strip):
    files, before, manifest, infos = _two_sheets(tmp_path, strip)
    made.lay(files, infos, str(tmp_path))
    made.apart(files, before, manifest, infos, str(tmp_path))
    picture = files['f.ptcl'][0]['picture']
    assert picture['file'] == 'pictures/flow.png', 'the first picture alone: ' + picture['file']
    second = picture['second']
    assert (second['across'], second['down'], second['frames']) == (8, 1, 8)
    assert (second['play'], second['every'], second['first_random'], second['join']) == ('loop', 4, [0.0, 1.0], 'add')
    return files['f.ptcl'][0]


def test_a_strips_second_sheet_is_worn_apart_with_its_own_play(tmp_path):
    """BUG-5e1a7bf6 (SUPERPOWER's lightning): the second sheet was baked onto the first and showed the first's cell, so where the two
    cells never met the bolt was black; each takes its own."""
    assert _worn_apart(tmp_path, True)['trail']


def test_a_cards_second_sheet_is_worn_apart_with_its_own_play(tmp_path):
    _worn_apart(tmp_path, False)
    files, before, manifest, infos = _two_sheets(tmp_path, False, second=1)
    made.lay(files, infos, str(tmp_path))
    was = copy.deepcopy(files)
    for e in was['f.ptcl']:
        e.pop('places', None)
    made.apart(files, before, manifest, infos, str(tmp_path))
    assert 'second' not in files['f.ptcl'][0]['picture'] and files == was, 'a second picture of one cell stays baked'


def test_a_looping_and_a_clamped_sheet_are_made_not_held():
    """The player has played both since #2165; the gate's list did not say so, and 51 moves (HYPER BEAM, HYDRO PUMP,
    THUNDERBOLT, FLAMETHROWER, PSYCHIC ...) were held whole."""
    for play in ('loop', 'clamp'):
        files = {'f': [{'name': 'a', 'picture': {'file': 'pictures/p.png', 'across': 4, 'down': 1, 'frames': 4, 'play': play, 'every': 4}}]}
        move = {'unread': [], 'steps': [{'at': 0, 'to': 9, 'do': 'particle', 'handle': 0, 'file': 'f'}]}
        assert made.lacks(move, files, {}) == [], play


def test_every_word_the_player_takes_is_on_the_drawn_list():
    """The words src/made_move.rs and made_play.rs compare `draw`, `combine` and a sheet's `play` with: each is on `made.DRAWN`, or
    the gate holds a move the game would play."""
    src = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'src')
    words = set()
    for name in ('made_move.rs', 'made_play.rs'):
        with open(os.path.join(src, name), encoding='utf-8') as f:
            text = f.read().split('#[cfg(test)]')[0]
        words |= set(re.findall(r'\.(?:draw|play|combine)\s*(?:==|!=)\s*"(\w+)"', text))
        for arms in re.findall(r'matches!\(\w+\.(?:draw|play|combine)\.as_str\(\),([^)]*)\)', text):
            words |= set(re.findall(r'"(\w+)"', arms))
        for block in re.findall(r'match \w+\.(?:play|combine)\.as_str\(\) \{(.*?)\n\s*\};?\n', text, re.S):
            words |= set(re.findall(r'"(\w+)"(?= *(?:\||=>| if ))', block))
    assert {'loop', 'clamp', 'held', 'random', 'stretched', 'along', 'mix', 'add'} <= words, words      # the walk finds them
    assert not words - made.DRAWN, sorted(words - made.DRAWN)


def test_a_shifted_emitters_second_places_follow_the_pictures_that_change_places():
    """BUG-5e1a7be6: TAKE DOWN's aura_main covered the whole comet. Its program reads the drawn picture (its second slot) at the
    mesh's second places; `shifted` makes that slot the card's `picture`, so the number it is told by changes with it."""
    pictures = [{'file': name, 'across': 1, 'down': 1, 'slot': i} for i, name in enumerate(('flow', 'shock'))]
    for told, want in (([1], [0]), ([0], [1]), ([0, 1], [0, 1])):
        e = {'shift': [0.3, 0.3], 'second_places': list(told)}
        made.shifted(e, pictures[1], pictures[0])
        assert e['picture']['file'] == 'pictures/shock.png' and e['second_places'] == want


def test_a_mesh_picture_turned_half_round_at_its_start_lies_light_at_the_rings_outer_rim():
    """BUG-5e1a7cb9, GLARE's rings (ew137_eye `ring`): the program turns the place about the picture's middle first, then lays it
    times and from its start, slid. Dropped, the ramp's light lay inside the band: a filled pink haze for two thin circles."""
    from moves import made
    # the ramp of fxpt_0_mask003_m's alpha down the picture, every twentieth
    ramp = [0, 0, 0, .01, .02, .03, .05, .08, .12, .16, .22, .29, .36, .44, .53, .62, .71, .79, .87, .96, 1]

    def alpha(place):
        at = min(max(place, 0.0), 1.0) * 20
        lo = min(int(at), 19)
        return ramp[lo] + (ramp[lo + 1] - ramp[lo]) * (at - lo)

    e = {'mesh': {}, 'picture': {}, 'slide': [[1.0, 1.0, 0.0, -0.05], [1.0, 1.0, 0.0, 0.0]], 'places': [{'turn': [0.0, 3.14159, 0.0], 'at': [0.0, -0.39], 'slide': [0.0, 0.05]}]}
    made.wear(e, [{'slot': 0, 'file': 'p', 'wrap': ['clamp', 'clamp']}])
    (_across, down, _x, slid), (_from_x, start) = e['slide'][0], e['slide_at'][0]
    # the ring's own places: the outer rim reads 0.01 down the picture, half way in 0.75, the inner rim 0.98
    seen = [[round(alpha(v * down + start + slid * age), 2) for v in (0.01, 0.75, 0.98)] for age in (6, 12)]
    for got, want in zip(seen, ([1.0, 0.07, 0.0], [0.67, 0.0, 0.0])):
        assert all(abs(a - b) <= 0.05 for a, b in zip(got, want)), (seen, e)
    assert e['slide'][0][0] == -1.0 and e['slide_at'][0][0] == 1.0, 'across as well: half round'


def turned_mesh(turns, third=False, uv2=False):
    """A worn mesh of two pictures whose places say the start angles `turns` (radians; None: none), as `made.wear` leaves it."""
    mesh = {'uv': [[1.0, 0.5], [0.5, 1.0]]}
    if uv2:
        mesh['uv2'] = [[0.0, 0.5], [0.5, 0.0]]
    e = {'mesh': mesh, 'picture': {'tiles': True}, 'places': [{'turn': [0.0, t, 0.0]} if t else {} for t in turns]}
    if uv2:
        e['second_places'] = [1]
    slot = lambda name: {'file': name, 'wrap': ['repeat', 'repeat']}
    made.wear(e, [slot('a'), slot('b')] + ([slot('c')] if third else []))
    return e


def test_a_mesh_s_picture_turned_by_any_angle_is_read_at_places_turned_about_the_middle():
    """BUG-5e1a7cb9: the vertex program turns the place about the picture's middle first (u' = u cos a + v sin a, v' = v cos a -
    u sin a, from the middle), then takes times and slide; only half turns were laid."""
    quarter = [[0.5, 0.0], [1.0, 0.5]]
    both = turned_mesh([math.pi / 2, math.pi / 2])
    assert both['mesh']['uv'] == quarter and 'uv2' not in both['mesh'] and not both.get('second_places')
    one = turned_mesh([None, math.pi / 2])
    assert one['mesh']['uv'] == [[1.0, 0.5], [0.5, 1.0]] and one['mesh']['uv2'] == quarter and one['second_places'] == [1]
    first = turned_mesh([math.pi / 2, None])
    assert first['mesh']['uv2'] == quarter and first['mesh']['uv'] == [[1.0, 0.5], [0.5, 1.0]] and first['second_places'] == [0]      # the unturned set stays first
    # A third picture reads the mesh's own places, which stay.
    kept = turned_mesh([math.pi / 2, math.pi / 2], third=True)
    assert kept['mesh']['uv'] == [[1.0, 0.5], [0.5, 1.0]] and kept['mesh']['uv2'] == quarter and kept['second_places'] == [0, 1]
    # A picture read at the second places is turned from those.
    second = turned_mesh([None, math.pi / 2], uv2=True)
    assert second['mesh']['uv2'] == [[0.5, 1.0], [0.0, 0.5]] and second['second_places'] == [1]
    # Three sets of places would be wanted and a mesh has two: the turns are left, as before.
    three = turned_mesh([math.pi / 2, math.pi / 4], third=True)
    assert three['mesh'] == {'uv': [[1.0, 0.5], [0.5, 1.0]]}
    assert turned_mesh([None, None])['mesh'] == {'uv': [[1.0, 0.5], [0.5, 1.0]]}
