"""Riding (ride_rule.py, design 0.13.0 RD-1 and RD-6): on made-up packs, a kind whose animation config has a ride state gets
the ride clips and a kind without one gets none; a rider's clip is carried onto another skeleton by bone name; a kind is
rideable only when both its own model and the player's model carry the motions. The checks over the real packs need your own
Let's Go files (FIRERED_LETSGO_ROMFS) and are skipped without them.
Run: python -m pytest tools/letsgo/test_ride_rule.py (or run the file)."""
import os, shutil, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, anim_names
import import_letsgo_pokemon as pokemon
import ride_rule
from test_clip_names import config, pack
from test_people_clips import anim

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def made_up(dex, states):
    """A pack pm<dex>_00 whose config lists a wait and a walk clip of kind `dex` and a battle wait; `states` is what the
    config also names (the paths of its state machine)."""
    names = ['ri%04d_wait01_loop' % dex, 'ri%04d_walk01_loop' % dex, 'ba10_waitA01']
    cfg = config([(n, 'pm%04d_00_%s.gfbanm' % (dex, n)) for n in names]) + b''.join(b'\x00' + s.encode() + b'\x00' for s in states)
    path = pack([(cfg, None)] + [(anim(31), 'pm%04d_00_%s.gfbanm' % (dex, n)) for n in names])
    named = os.path.join(os.path.dirname(path), 'pm%04d_00.gfpak' % dex)
    shutil.move(path, named)
    return named


def test_a_kind_with_the_ride_state_gets_the_ride_clips_and_one_without_gets_none():
    ride = made_up(9999, ['Top/ride_default', 'Top/ride_default/ride9999_move', 'Top/ride_default/ride9999_move/ri9999_wait01_loop',
                          'Top/ride_default/ride9999_move/ri9999_walk01_loop', 'Top/battle_default/ba10_waitA01'])
    clips = pokemon.clips_for(ride)
    assert list(clips)[:8] == ['Idle', 'Walk', 'Run', 'Attack', 'Special', 'Hurt', 'Faint', 'FieldIdle'], 'the game relies on these places'
    assert clips['RideIdle'] is not None and clips['RideWalk'] is not None and 'RideJump' not in clips
    # The same clips in the pack, but no ride state in its config: nothing to ride.
    plain = made_up(9998, ['Top/battle_default/ba10_waitA01'])
    assert not [k for k in pokemon.clips_for(plain) if k.startswith('Ride')]
    # A ride state that is not this kind's own (another kind's clips listed under it) gives this kind nothing.
    other = made_up(9997, ['Top/ride_default/ride9996_move/ri9996_wait01_loop'])
    assert not [k for k in pokemon.clips_for(other) if k.startswith('Ride')]


def bone(name, parent, trans, rot=(0., 0., 0.)):
    return dict(name=name, parent=parent, trans=trans, rot=rot, scale=(1., 1., 1.), rigid=False)


def test_a_rider_clip_is_carried_by_bone_name_onto_a_longer_skeleton():
    src = [bone('Origin', -1, (0., 0., 0.)), bone('Waist', 0, (0., 58., 0.)), bone('Arm', 1, (8., 0., 0.)), bone('Neck', 1, (13., 0., 0.)),
           bone('Bag', 1, (3., 3., 0.))]
    dst = [bone('Origin', -1, (0., 0., 0.)), bone('Waist', 0, (0., 63., 0.)), bone('Arm', 1, (9., 0., 0.)), bone('Neck', 1, (14., 0., 0.))]
    still = (0., 0., 0., 1.)
    turned = (0.0, 0.7071, 0.0, 0.7071)
    clip = dict(frames=3, fps=60, visible={}, events=[], bones={
        'Origin': dict(scale=None, rot=None, trans=[(0, (0., 0., 0.)), (2, (0., 0., 200.))]),
        'Waist': dict(scale=None, rot=[(0, still)], trans=[(0, (0., 118., -26.)), (2, (0., 120., -26.))]),
        'Arm': dict(scale=None, rot=[(0, still), (2, turned)], trans=[(0, (8., 0., 0.)), (2, (8., 1., 0.))]),   # turns and moves
        'Neck': dict(scale=None, rot=[(0, still)], trans=[(0, (13., 0., 0.))]),              # only repeats the source's bind pose
        'Bag': dict(scale=None, rot=[(0, turned)], trans=None),                              # the target has no bag
    })
    got = ride_rule.retarget(clip, src, dst, seat_lift=-1.5)['bones']
    assert set(got) == {'Origin', 'Waist', 'Arm'}, set(got)
    assert got['Origin']['trans'] == clip['bones']['Origin']['trans']
    assert got['Waist']['trans'] == [(0, (0., 116.5, -26.)), (2, (0., 118.5, -26.))], 'the pelvis keeps the mount\'s place, less the seat lift'
    assert got['Waist']['rot'] is None, 'a rotation that only repeats the source\'s bind pose is the target\'s own'
    assert got['Arm']['rot'] == clip['bones']['Arm']['rot']
    assert got['Arm']['trans'] == [(0, (9., 0., 0.)), (2, (9., 1., 0.))], 'a translation is the key plus the difference of the two bind poses'


def test_rideable_needs_the_kinds_motions_on_both_models():
    manifest = [dict(key='red', clips=['Idle', 'Walk', 'Run', 'Ride0059Idle', 'Ride0059Walk', 'Ride0143Idle']),
                dict(key='arcanine', dex=59, clips=['Idle', 'RideIdle', 'RideWalk']),
                dict(key='snorlax', dex=143, clips=['Idle', 'RideIdle', 'RideWalk']),      # the player lacks its walk
                dict(key='onix', dex=95, clips=['Idle', 'RideIdle', 'RideWalk']),          # the player has none of its motions
                dict(key='pidgey', dex=16, clips=['Idle', 'Walk'])]
    assert ride_rule.mark_rideable(manifest, 'red') == 1
    assert {e['key']: e.get('rideable') for e in manifest if e.get('dex')} == {'arcanine': True, 'snorlax': False, 'onix': False, 'pidgey': False}
    manifest[0]['clips'].append('Ride0143Walk')
    manifest[0]['ride_sea'] = [59]
    ride_rule.mark_rideable(manifest, 'red')
    assert manifest[2]['rideable'] is True
    assert [e.get('ride_medium') for e in manifest[1:3]] == ['water', 'land'], 'a sea state in the player pack makes a water rider'


def test_the_players_float_is_lent_to_a_swimmer(monkeypatch):
    """The swimmers' packs hold no floating motion; the player's hold one. Lent as `Float`, carried by bone name, its pelvis
    moved by the difference of the two standing pelvises (58 to 78 here: the float's 87 becomes 107)."""
    body = lambda waist, arm: [bone('Origin', -1, (0., 0., 0.)), bone('Waist', 0, (0., waist, 0.)), bone('Arm', 1, (arm, 0., 0.))]
    packs = {'hero.gfpak': body(58., 8.), 'tr0036_00_swimmerm.gfpak': body(78., 11.), 'tr0037_00_swimmerf.gfpak': body(72., 9.),
             'tr9999_00_swimmerm.gfpak': [bone(n, -1, (0., 1., 0.)) for n in ('Waist', 'Tail', 'Wing', 'Horn')]}
    spread = (0.0, 0.7071, 0.0, 0.7071)
    float_ = dict(frames=161, fps=60, visible={}, events=[], bones={
        'Waist': dict(scale=None, rot=[(0, (0., 0., 0., 1.))], trans=[(0, (-4., 87., -16.)), (160, (-4., 89., -16.))]),
        'Arm': dict(scale=None, rot=[(0, spread)], trans=None)})
    monkeypatch.setattr(ride_rule, 'player_model', lambda pack: (pack, dict(bones=packs[pack])))
    monkeypatch.setattr(ride_rule.gfpak, 'name_hashes', lambda pack: {})
    monkeypatch.setattr(ride_rule.anim_names, 'resolve', lambda files, hashes: {'fi0160_float01_loop': float_} if files == 'hero.gfpak' else {})
    lines = []
    got = ride_rule.float_clips('hero.gfpak', 'tr0036_00_swimmerm.gfpak', lines)
    clip = got['Float']
    assert list(got) == ['Float'] and not lines and (clip['frames'], clip['fps']) == (161, 60), 'a loop of 2.68 s'
    assert clip['bones']['Waist']['trans'] == [(0, (-4., 107., -16.)), (160, (-4., 109., -16.))]
    assert clip['bones']['Arm']['rot'] == [(0, spread)]
    # The waist's mean height as the model is made: the file is in centimetres, and the model's own floor lift stands under it.
    assert ride_rule.float_waist(clip, 0.0) == 1.08 and ride_rule.float_waist(clip, 0.02) == 1.1
    assert ride_rule.float_clips('hero.gfpak', 'tr0001_00_hiker.gfpak', lines) == {} and not lines, 'no swimmer, no clip'
    assert ride_rule.float_clips('tr0037_00_swimmerf.gfpak', 'tr0036_00_swimmerm.gfpak', lines) == {}
    assert 'holds no floating motion' in lines[-1]
    assert ride_rule.float_clips('hero.gfpak', 'tr9999_00_swimmerm.gfpak', lines) == {}
    assert 'shares only 25% of the bones' in lines[-1], lines


def test_real_packs_the_swimmers_take_every_bone_of_the_float():
    if not ROMFS:
        print('SKIPPED test_real_packs_the_swimmers_take_every_bone_of_the_float: no FIRERED_LETSGO_ROMFS (the real packs are not here)')
        return
    tr = os.path.join(ROMFS, 'bin', 'archive', 'chara', 'data', 'tr')
    hero = os.path.join(tr, 'tr0001_00_hero.gfpak')
    for pack, low, high in (('tr0036_00_swimmerm', 0.5, 1.3), ('tr0037_00_swimmerf', 0.5, 1.3), ('tr0037_02_swimmerf', 0.5, 1.3)):
        lines = []
        clip = ride_rule.float_clips(hero, os.path.join(tr, pack + '.gfpak'), lines)['Float']
        assert not lines and round(clip['frames'] / clip['fps'], 2) == 2.68 and {'Waist', 'LThigh', 'RArm'} <= set(clip['bones'])
        assert low < ride_rule.float_waist(clip, 0.0) < high, (pack, ride_rule.float_waist(clip, 0.0))


def test_real_packs_eighteen_kinds_have_their_riders():
    if not ROMFS:
        print('SKIPPED test_real_packs_eighteen_kinds_have_their_riders: no FIRERED_LETSGO_ROMFS (the real packs are not here)')
        return
    arc = os.path.join(ROMFS, 'bin', 'archive')
    kinds = set()
    for dex in range(1, 152):
        path = os.path.join(arc, 'pokemon', 'pm%04d_00.gfpak' % dex)
        files = gfpak.read(path)
        named = anim_names.resolve(files, gfpak.name_hashes(path))
        if {'RideIdle', 'RideWalk'} <= set(ride_rule.pokemon_ride_clips(files, named, dex)):
            kinds.add(dex)
    hero = os.path.join(arc, 'chara', 'data', 'tr', 'tr0001_00_hero.gfpak')
    files = gfpak.read(hero)
    named = anim_names.resolve(files, gfpak.name_hashes(hero))
    riders = {dex for (dex, kind) in ride_rule.ride_clips(files, named) if kind == 'Walk'}
    assert kinds <= riders and len(kinds) == 18, (sorted(kinds), sorted(riders))
    assert (85, 'Jump') in ride_rule.ride_clips(files, named), 'the rider has the jump of DODRIO'
    assert ride_rule.sea_kinds(files) == {25, 130, 131}, ride_rule.sea_kinds(files)


if __name__ == '__main__':
    for k, v in list(globals().items()):
        if k.startswith('test_'):
            v()
            print('ok', k)
