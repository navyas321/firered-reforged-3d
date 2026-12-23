"""Let's Go's placed effects: list 9 as a zone's `effects`, and their particle files read into world/effects.json."""
import json
import struct

from moves import lg_particles
from world import made_effects


def row(x, y, z, path, mark=made_effects.NONE):
    return {'at': (x, y, z), 'yaw': 0.0, 'scale': (0.8, 1.0, 0.8), 'strings': [path], 'mark': mark}


JET = 'bin/field/effect/particle/ef_env_silph_fountain/ef_env_silph_fountain.ptcl'


def test_a_placed_effect_is_written_in_the_zone_s_cells():
    rows = [row(1050.0, 25.0, 650.0, JET), None, row(300.0, 0.0, 200.0, JET, mark=0xba58a12ca45ea290)]
    assert made_effects.placed(rows, (2.0, 1.0)) == [
        {'name': 'ef_env_silph_fountain', 'file': JET, 'at': [8.5, 0.25, 5.5], 'turn': 0.0, 'scale': [0.8, 1.0, 0.8]},
        {'name': 'ef_env_silph_fountain', 'file': JET, 'at': [1.0, 0.0, 1.0], 'turn': 0.0, 'scale': [0.8, 1.0, 0.8], 'when': 'ba58a12ca45ea290'}]


def one_emitter(once):
    """A particle file of one emitter block (the moves' reader takes 0x1088 bytes of it), marked to fire once or not."""
    def section(tag, size, child=None, data=0x20):
        none = 0xFFFFFFFF
        return tag.encode() + struct.pack('<IIIIIIHH', size, none if child is None else child, none, none, data, 0, 0, 0)
    block = bytearray(lg_particles.BLOCK)
    block[lg_particles.ONCE] = once
    d = bytearray(0x40) + section('ESET', 0x40, child=0x20, data=0x100) + section('EMTR', 0x20 + len(block)) + block
    d[0:4] = b'VFXB'
    d[0x40 + 0x100 + 0x10:0x40 + 0x100 + 0x14] = b'fire'
    d[0x80 + 0x10:0x80 + 0x14] = b'ring'
    return bytes(d)


def test_every_effect_a_zone_places_is_made_once_in_the_player_s_form(tmp_path):
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a' / 'ef_a.ptcl').write_bytes(one_emitter(0))
    (world / 'zones').mkdir(parents=True)
    here = {'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}
    gone = {'name': 'ef_b', 'file': 'bin/field/effect/particle/b/ef_b.ptcl'}
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [here, gone]}))
    (world / 'zones' / 'two.json').write_text(json.dumps({'effects': [here]}))
    (world / 'zones' / 'none.json').write_text('{}')
    said = []
    made_effects.make(str(romfs), str(world), log=said.append)
    out = json.loads((world / 'effects.json').read_text())
    assert list(out['effects']) == ['ef_a'] and out['not_made'] == ['ef_b'] and len(said) == 1
    (e,) = out['effects']['ef_a']['emitters']
    assert e['name'] == 'ring' and e['loop'] is True and 'life' in e and 'slots' not in e
