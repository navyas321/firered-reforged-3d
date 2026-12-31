"""Let's Go's placed effects: list 9 as a zone's `effects`, and their particle files read into world/effects.json."""
import json
import struct

import import_letsgo_effects
import lg_particle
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


def one_emitter():
    def section(tag, size, child=None, data=0x20):
        none = 0xFFFFFFFF
        return tag.encode() + struct.pack('<IIIIIIHH', size, none if child is None else child, none, none, data, 0, 0, 0)
    d = bytearray(0x40) + section('ESET', 0x40, child=0x20, data=0x100) + section('EMTR', 0x20 + lg_particles.BLOCK) + bytearray(lg_particles.BLOCK)
    d[0:4] = b'VFXB'
    d[0x40 + 0x100 + 0x10:0x40 + 0x100 + 0x14] = b'fire'
    d[0x80 + 0x10:0x80 + 0x14] = b'ring'
    return bytes(d)


def test_every_effect_a_zone_places_is_read_once(tmp_path):
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a' / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    here = {'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}
    gone = {'name': 'ef_b', 'file': 'bin/field/effect/particle/b/ef_b.ptcl'}
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [here, gone]}))
    (world / 'zones' / 'two.json').write_text(json.dumps({'effects': [here]}))
    (world / 'zones' / 'none.json').write_text('{}')
    said = []
    made_effects.make(str(romfs), str(world), log=said.append)
    out = json.loads((world / 'effects.json').read_text())
    assert list(out['effects']) == ['ef_a'] and [(e['set'], e['name']) for e in out['effects']['ef_a']['emitters']] == [('fire', 'ring')]
    # the scenes' own effects (made_effects.SCENES) are read too: this made-up folder holds no file of theirs, so each is named
    assert out['not_made'] == ['ef_b', *made_effects.SCENES] and len(said) == 1 + len(made_effects.SCENES)


def test_each_emitter_holds_what_the_player_bears_particles_by_and_its_picture(tmp_path, monkeypatch):
    """The game reads the made moves' form: without a life, a count and a size no particle of a placed effect is born; a world effect
    goes on (`loop`)."""
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a' / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    reading = lg_particle.read(one_emitter())
    reading['emitters'][0]['slots'] = [{'picture': 'glow', 'slot': 0}]
    reading['bntx'] = (0, 0)
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: reading)

    def export(m, r, wanted, out_dir, seen, saved):
        from PIL import Image
        Image.new('RGBA', (8, 8), (0, 0, 0, 0)).save(out_dir + '/glow.png')
        return {(name, form): name for name, form in wanted}

    monkeypatch.setattr(import_letsgo_effects, 'export_pictures', export)
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    e, = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    assert {'delay', 'duration', 'count', 'every', 'life', 'size', 'colour', 'alpha', 'blend', 'loop'} <= set(e)
    assert e['picture'] == {'file': 'pictures/glow.png', 'across': 1, 'down': 1, 'frames': 1}
    assert (world / 'effects' / e['picture']['file']).is_file()      # where the game looks: under world/effects


def test_a_sheet_s_cells_are_shown_in_the_order_its_table_gives(tmp_path, monkeypatch):
    """The Cerulean fountain's splashes name 16 steps over 8 cells, each held a step or three. Drawn as 16 frames of an 8 cell
    sheet, the second half of a splash's life showed the whole splash again, and the fountain was one white lump."""
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a' / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    reading = lg_particle.read(one_emitter())
    reading['emitters'][0]['slots'] = [{'picture': 'glow', 'slot': 0, 'table': [0, 0, 0, 1]}]
    reading['bntx'] = (0, 0)
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: reading)
    name = lg_particles.read(one_emitter(), world=True)[0]['name']

    def give(folder, data, out_dir, infos):
        from pathlib import Path
        from PIL import Image
        Path(out_dir, 'pictures').mkdir(parents=True, exist_ok=True)
        Image.new('RGBA', (16, 8), (0, 0, 0, 0)).save(Path(out_dir, 'pictures/far.png'))
        return {(0, name): {'file': 'pictures/far.png', 'across': 2, 'down': 1, 'frames': 4}}

    from moves import made
    monkeypatch.setattr(made, 'give_borrowed', give)
    monkeypatch.setattr(import_letsgo_effects, 'export_pictures', lambda *a: {})
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    e, = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    # the first cell for three quarters of the life, then the second (a place in the sheet from 0 to 1, the middle of the cell)
    assert e['picture']['frames_at'] == [[0.0, 0.25], [0.749, 0.25], [0.75, 0.75], [0.999, 0.75]]


def test_a_shaft_s_shape_is_broken_by_the_grain_that_lies_over_it(tmp_path, monkeypatch):
    """A card whose first picture is a shape drawn once and whose second one tiles (Viridian Forest's light shafts: a blur and a
    flow of streaks): Let's Go lays the two over each other. The shape alone was drawn, a solid white beam with cut ends."""
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a' / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    reading = lg_particle.read(one_emitter())
    reading['emitters'][0]['slots'] = [{'picture': 'blur', 'slot': 0, 'wrap': ['clamp', 'clamp']},
                                       {'picture': 'flow', 'slot': 1, 'wrap': ['repeat', 'repeat']}]
    reading['bntx'] = (0, 0)
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: reading)

    def export(m, r, wanted, out_dir, seen, saved):
        from PIL import Image
        Image.new('RGBA', (8, 8), (200, 200, 200, 200)).save(out_dir + '/blur.png')
        Image.new('RGBA', (4, 4), (51, 51, 51, 255)).save(out_dir + '/flow.png')
        return {(name, form): name for name, form in wanted}

    monkeypatch.setattr(import_letsgo_effects, 'export_pictures', export)
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    e, = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    from PIL import Image
    with Image.open(world / 'effects' / e['picture']['file']) as img:
        assert img.convert('RGBA').size == (8, 8)
        assert img.convert('RGBA').getpixel((3, 3)) == (40, 40, 40, 200)      # a fifth of the light, the shape's own outline


def test_a_shaft_s_cover_is_its_shape_alone_and_the_third_picture_is_added(tmp_path, monkeypatch):
    """Viridian Forest's shafts were all but unseen: the grain thinned their cover as well as their colour, and the third
    picture, which lies in another file, was not read. Their program takes the cover from the shape alone and adds the third."""
    from PIL import Image
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    folder = romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a'
    folder.mkdir(parents=True)
    (folder / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    reading = lg_particle.read(one_emitter())
    reading['emitters'][0]['slots'] = [{'picture': 'blur', 'slot': 0, 'wrap': ['clamp', 'clamp']},
                                       {'picture': 'flow', 'slot': 1, 'wrap': ['repeat', 'repeat']}]
    reading['bntx'] = (0, 0)
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: reading)

    def export(m, r, wanted, out_dir, seen, saved):
        Image.new('RGBA', (8, 8), (200, 200, 200, 200)).save(out_dir + '/blur.png')
        Image.new('RGBA', (4, 4), (51, 51, 51, 51)).save(out_dir + '/flow.png')
        return {(name, form): name for name, form in wanted}

    def of_slot(particles, data, r, out_dir, number):
        if number != 2:
            return {}, {}
        Image.new('RGBA', (4, 4), (60, 60, 60, 60)).save(out_dir + '/third.png')
        return {0: {'picture': 'third', 'slot': 2, 'file': 'third', 'wrap': ['repeat', 'repeat']}}, {}

    monkeypatch.setattr(import_letsgo_effects, 'export_pictures', export)
    monkeypatch.setattr(made_effects, 'of_slot', of_slot)
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    e, = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    with Image.open(world / 'effects' / e['picture']['file']) as img:
        r, _g, _b, a = img.convert("RGBA").getpixel((3, 3))
        assert abs(r - 100) <= 2 and a == 200      # (the resize rounds a step or two off)


def test_a_tiling_card_wears_the_third_picture_its_program_reads_from_a_scene_s_file(tmp_path, monkeypatch):
    """BUG-5e1a7bb5 (the S.S. Anne's sheets): the third picture their program multiplies in is a gradient that lies only with a
    scene's effects, and their first two tile. It was looked for among the field's files alone and given to a clamped card
    alone, so the sheets stood whole up to a straight top edge."""
    from PIL import Image
    from moves import made, lg_particles
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    folder = romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a'
    folder.mkdir(parents=True)
    (folder / 'ef_a.ptcl').write_bytes(one_emitter())
    scene = romfs / 'bin' / 'demo' / 'res' / 'effect' / 'ev'
    scene.mkdir(parents=True)
    (scene / 'ev.ptcl').write_bytes(b'the scene file')
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    two = [{'picture': 'net', 'slot': k, 'cells': 1, 'wrap': ['repeat', 'repeat']} for k in (0, 1)]
    mask = {'picture': 'mask', 'slot': 2, 'cells': 1, 'wrap': ['repeat', 'repeat']}
    mine, theirs = lg_particle.read(one_emitter()), lg_particle.read(one_emitter())
    mine['emitters'][0].update(slots=list(two), unnamed=[(2, 7)])
    mine['bntx'] = theirs['bntx'] = (0, 0)
    theirs['pictures'] = {'mask': {}}
    named = dict(mine, emitters=[dict(mine['emitters'][0], slots=[*two, mask])])
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: theirs if data == b'the scene file' else named if more else mine)
    monkeypatch.setattr(made, 'holders', lambda f, ids, elsewhere=None: {7: (str(scene / 'ev.ptcl'), 'mask')} if elsewhere else {})
    places = [{'slide': [0.01, 0]}, {'slide': [0, 0.01]}, {'turn': [0, 3.1416, 0]}]
    read = lg_particles.read
    monkeypatch.setattr(lg_particles, 'read', lambda data, **kw: [dict(e, **({'places': places} if kw.get('places') else {})) for e in read(data, **kw)])

    def export(m, r, wanted, out_dir, seen, saved):
        for name, _form in wanted:
            Image.new('RGBA', (8, 8), (200, 200, 200, 200)).save('%s/%s.png' % (out_dir, name))
        return {(name, form): name for name, form in wanted}

    monkeypatch.setattr(import_letsgo_effects, 'export_pictures', export)
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    out = json.loads((world / 'effects.json').read_text())
    assert 'ef_a' not in out['not_made']
    e, = out['effects']['ef_a']['emitters']
    third = e['picture']['third']
    assert third['file'].endswith('mask.png') and 'join' not in third and 'colour_join' not in third, third
    assert len(e['picture']['wrap']) == 3 and e['places'][2] == {'turn': [0, 3.1416, 0]}, e


def test_a_mist_s_grain_takes_its_shape_from_the_sheet_of_another_file(tmp_path, monkeypatch):
    """A card whose first picture tiles (Pokemon Tower's mist: a soft noise) and whose shapes are a sheet of puffs that lies in
    another particle file: the puff is what is drawn, broken by the grain. The noise alone was drawn, a slab with straight edges."""
    from PIL import Image
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    folder = romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a'
    folder.mkdir(parents=True)
    (folder / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    reading = lg_particle.read(one_emitter())
    reading['emitters'][0]['slots'] = [{'picture': 'noise', 'slot': 0, 'cells': 1, 'wrap': ['repeat', 'repeat']},
                                       {'picture': 'noise', 'slot': 2, 'cells': 1, 'wrap': ['repeat', 'repeat']}]
    reading['emitters'][0]['unnamed'] = [(1, 7)]
    from moves import lg_particles
    read = lg_particles.read      # a puff that sinks would carry its clear half under the floor
    monkeypatch.setattr(lg_particles, 'read', lambda data, **kw: [dict(e, fall=[0.0, -0.01, 0.0]) for e in read(data, **kw)])
    reading['bntx'] = (0, 0)
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: reading)

    def export(m, r, wanted, out_dir, seen, saved):
        Image.new('RGBA', (4, 4), (51, 51, 51, 51)).save(out_dir + '/noise.png')
        return {(name, form): name for name, form in wanted}

    def elsewhere(particles, data, r, out_dir):
        Image.new('RGBA', (8, 8), (200, 200, 200, 200)).save(out_dir + '/puffs.png')
        return {0: {'picture': 'puffs', 'slot': 1, 'file': 'puffs', 'cells': 4, 'across': 2, 'down': 2, 'frames': 4}}, {}

    monkeypatch.setattr(import_letsgo_effects, 'export_pictures', export)
    monkeypatch.setattr(made_effects, 'shapes_elsewhere', elsewhere)
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    e, = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    assert (e['picture']['across'], e['picture']['down'], e['picture']['frames']) == (2, 2, 4), e['picture']
    with Image.open(world / 'effects' / e['picture']['file']) as img:
        assert img.convert('RGBA').size == (8, 8)
        # (Changed with the mist's thinner wisps and soft floor edge: the grain the file names a second time lies over it too, and a
        # floor puff fades to nothing at its middle, where the floor cuts the card; Let's Go fades it there by depth.)
        px = lambda y: img.convert('RGBA').getpixel((5, y))
        assert px(4) == (7, 7, 7, 7), px(4)          # the top of a cell: a fifth of a fifth
        assert px(5) == (3, 3, 3, 3), px(5)          # half way down to the middle
        assert px(6) == (0, 0, 0, 0), px(6)          # under the floor
    assert not e.get('turn_random') and not e.get('spin') and not e.get('spin_random')      # the soft edge stays at the floor
    assert not e.get('fall'), e.get('fall')


def test_a_floor_mist_the_game_fades_by_depth_wears_its_grain_once(tmp_path, monkeypatch):
    """The Seafoam Islands' mist was all but invisible: its grain, named twice and held still, was its own square (a fifth of a
    fifth of the puff), and where Let's Go lays a pale mist over the whole floor ours showed bare dark ice."""
    from PIL import Image
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    folder = romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a'
    folder.mkdir(parents=True)
    (folder / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    reading = lg_particle.read(one_emitter())
    reading['emitters'][0]['slots'] = [{'picture': 'noise', 'slot': 0, 'cells': 1, 'wrap': ['repeat', 'repeat']},
                                       {'picture': 'noise', 'slot': 2, 'cells': 1, 'wrap': ['repeat', 'repeat']}]
    reading['emitters'][0]['unnamed'] = [(1, 7)]
    from moves import lg_particles
    read = lg_particles.read      # a puff that sinks would carry its clear half under the floor
    monkeypatch.setattr(lg_particles, 'read', lambda data, **kw: [dict(e, soft=1.0) for e in read(data, **kw)])
    reading['bntx'] = (0, 0)
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: reading)

    def export(m, r, wanted, out_dir, seen, saved):
        Image.new('RGBA', (64, 64), (60, 60, 60, 60)).save(out_dir + '/noise.png')
        return {(name, form): name for name, form in wanted}

    def elsewhere(particles, data, r, out_dir):
        Image.new('RGBA', (128, 128), (200, 200, 200, 200)).save(out_dir + '/puffs.png')
        return {0: {'picture': 'puffs', 'slot': 1, 'file': 'puffs', 'cells': 4, 'across': 2, 'down': 2, 'frames': 4}}, {}

    monkeypatch.setattr(import_letsgo_effects, 'export_pictures', export)
    monkeypatch.setattr(made_effects, 'shapes_elsewhere', elsewhere)
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    e, = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    assert (e['picture']['across'], e['picture']['down'], e['picture']['frames']) == (2, 2, 4), e['picture']
    with Image.open(world / 'effects' / e['picture']['file']) as img:
        made = img.convert('RGBA')
        assert made.size == (128, 128)
    # The colour is the puff broken by its grain once. The see-through is the grain's over the whole card, faded to nothing at the
    # card's rim: a puff's own left most of its card clear, and about 130 cards on the floor lay as white patches, not a veil.
    assert made.getpixel((32, 32))[:3] == (47, 47, 47)
    card = made.crop((64, 64, 128, 128)).getchannel('A')
    cover = list(card.getdata())
    assert sum(v > 25 for v in cover) >= 0.6 * len(cover)
    assert sum(v > 127 for v in cover) <= 0.05 * len(cover)
    assert all(card.getpixel((x, y)) == 0 for x in range(64) for y in (0, 63)) and all(card.getpixel((x, y)) == 0 for y in range(64) for x in (0, 63))
    assert 0.15 <= sum(cover) / len(cover) / 255 <= 0.22


def test_an_emitter_whose_picture_lies_in_a_battle_effect_s_file_wears_it(tmp_path, monkeypatch):
    """A torch's sparks name a picture that only a battle effect's particle file holds: looked for in the field effects alone, they
    were drawn as flat squares."""
    from moves import made
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a' / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    name = lg_particles.read(one_emitter(), world=True)[0]['name']
    lent = {'file': 'pictures/far.png', 'across': 1, 'down': 1, 'frames': 1}

    def give(folder, data, out_dir, infos):
        if folder.replace('\\', '/').endswith('bin/battle/waza'):
            from pathlib import Path
            from PIL import Image
            Path(out_dir, 'pictures').mkdir(parents=True, exist_ok=True)
            Image.new('RGBA', (8, 8), (0, 0, 0, 0)).save(Path(out_dir, lent['file']))
            return {(0, name): dict(lent)}
        return {}

    monkeypatch.setattr(made, 'give_borrowed', give)
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    e, = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    assert e['picture'] == lent


def test_a_soft_emitter_keeps_its_picture_whole_and_says_soft():
    """Let's Go fades its mist by the scene's depth, and the game is to: the fade is not painted into the picture, and the card turns and sinks."""
    import tempfile
    from pathlib import Path
    from PIL import Image
    from moves import made
    out = Path(tempfile.mkdtemp()) / 'effects'
    (out / 'pictures').mkdir(parents=True)
    Image.new('RGBA', (4, 4), (51, 51, 51, 51)).save(out / 'pictures' / 'noise.png')
    Image.new('RGBA', (8, 8), (200, 200, 200, 200)).save(out / 'pictures' / 'puffs.png')
    slots = [{'picture': 'noise', 'file': 'noise', 'slot': 0, 'cells': 1, 'wrap': ['repeat', 'repeat']},
             {'picture': 'puffs', 'file': 'puffs', 'slot': 1, 'cells': 4, 'across': 2, 'down': 2, 'frames': 4}]
    e = {'name': 'mist', 'draw': None, 'soft': 1.0, 'spin': 0.5, 'fall': [0.0, -0.01, 0.0], 'picture': {'file': 'pictures/noise.png'}}
    made_effects.grain(made, e, slots, {}, str(out))
    with Image.open(out / e['picture']['file']) as img:
        assert img.convert('RGBA').getpixel((1, 2))[3] > 0      # nothing cut off under the middle (row 3 is the card's rim)
    assert e['spin'] == 0.5 and e['fall'] == [0.0, -0.01, 0.0] and e['soft'] == 1.0


def test_a_flat_floor_card_does_not_overwrite_the_faded_picture_of_an_upright_one(tmp_path):
    """One effect lays flat floor mist and upright puffs from the same two pictures: each has its own composed picture. They
    shared one name, so the flat card's whole picture was written over the faded one and the floor cut the puffs hard."""
    from PIL import Image
    from moves import made
    out = tmp_path / 'effects'
    (out / 'pictures').mkdir(parents=True)
    Image.new('RGBA', (4, 4), (51, 51, 51, 51)).save(out / 'pictures' / 'noise.png')
    Image.new('RGBA', (8, 8), (200, 200, 200, 200)).save(out / 'pictures' / 'puffs.png')
    slots = [{'picture': 'noise', 'file': 'noise', 'slot': 0, 'cells': 1, 'wrap': ['repeat', 'repeat']},
             {'picture': 'puffs', 'file': 'puffs', 'slot': 1, 'cells': 4, 'across': 2, 'down': 2, 'frames': 4}]
    upright, flat = ({'name': 'mist', 'draw': draw, 'picture': {'file': 'pictures/noise.png'}} for draw in (None, 'flat'))
    for e in (upright, flat):
        made_effects.grain(made, e, slots, {}, str(out))
    assert upright['picture']['file'] != flat['picture']['file'], upright['picture']
    with Image.open(out / upright['picture']['file']) as img:
        assert img.convert('RGBA').getpixel((1, 3)) == (0, 0, 0, 0)      # under the floor
    with Image.open(out / flat['picture']['file']) as img:
        assert img.convert('RGBA').getpixel((1, 3))[3] > 0


def test_a_card_that_shows_its_edges_wears_the_shapes_of_its_other_pictures(tmp_path):
    """The torch's aura names three pictures: a swirl that reaches its border, a puff that fades before it, and faint wisps.
    The swirl alone was a square with hard edges, and twenty of them made the flame a stack of orange squares."""
    from PIL import Image
    from moves import made
    out = tmp_path / 'effects'
    (out / 'pictures').mkdir(parents=True)
    Image.new('RGBA', (8, 8), (200, 0, 0, 255)).save(out / 'pictures' / 'swirl.png')
    puff = Image.new('RGBA', (8, 8), (0, 0, 0, 255))
    puff.paste((255, 0, 0, 255), (2, 2, 6, 6))
    puff.save(out / 'pictures' / 'puff.png')
    Image.new('RGBA', (8, 8), (128, 0, 0, 255)).save(out / 'pictures' / 'wisp.png')
    red = {'map': (2, 2, 2, 2), 'fmt': 0x1d01}
    slots = [{'picture': n, 'file': n, 'slot': i, 'cells': 1, 'wrap': w} for i, (n, w) in
             enumerate((('swirl', ['clamp', 'clamp']), ('puff', ['mirror', 'mirror']), ('wisp', ['clamp', 'clamp'])))]
    e = {'name': 'aura', 'blend': 'over', 'picture': {'file': 'pictures/swirl.png'}}
    made.lay({'f': [e]}, {'f': {'swirl': red}}, str(out))
    made_effects.grain(made, e, slots, {n: red for n in ('swirl', 'puff', 'wisp')}, str(out))
    with Image.open(out / e['picture']['file']) as img:
        img = img.convert('RGBA')
    assert img.getpixel((0, 0))[3] == 0 and img.getpixel((7, 4))[3] == 0, e['picture']
    assert 0 < img.getpixel((4, 4))[3] <= 200 * 128 // 255 + 1


def test_a_picture_of_packed_masks_is_not_drawn_as_a_colour(tmp_path):
    """The flame's drop holds a rim in red, its body in green and the outside in blue: drawn as a colour, the body was a bright
    green spot at every torch's foot. Its body says where the first colour lies over the second."""
    from PIL import Image
    out = tmp_path / 'effects'
    (out / 'pictures').mkdir(parents=True)
    drop = Image.new('RGBA', (2, 1))
    drop.putpixel((0, 0), (0, 200, 0, 255))
    drop.putpixel((1, 0), (0, 0, 255, 0))
    drop.save(out / 'pictures' / 'drop.png')
    Image.new('RGBA', (2, 1), (90, 90, 90, 255)).save(out / 'pictures' / 'grey.png')
    two = {'colour': [[0, 1, 0.6, 0.1]], 'colour_2': [[0, 0.8, 0.2, 0]]}
    e = dict(two, name='fire', picture={'file': 'pictures/drop.png', 'frames': 2})
    made_effects.unpack(e, str(out))
    assert e.get('combine') == 'mix' and e['picture']['linear'] and e['picture']['frames'] == 2, e
    with Image.open(out / e['picture']['file']) as img:
        assert img.convert('RGBA').getpixel((0, 0)) == (200, 200, 200, 255)
        assert img.convert('RGBA').getpixel((1, 0)) == (0, 0, 0, 0)
    plain = dict(two, name='smoke', picture={'file': 'pictures/grey.png'})
    made_effects.unpack(plain, str(out))
    assert plain == dict(two, name='smoke', picture={'file': 'pictures/grey.png'})


def test_a_mesh_whose_file_names_no_picture_wears_a_plain_white_one(tmp_path, monkeypatch):
    """A fountain's jet: a mesh with a colour and no texture. The game draws no emitter without a picture. One whose picture only
    lies in another file, or is not a mesh, is left as it is."""
    from moves import lg_particles
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a' / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    reading = lg_particle.read(one_emitter())
    first = reading['emitters'][0]
    first.update(slots=[], name='jet')
    first.pop('unnamed', None)
    reading['emitters'] = [first, dict(first, name='borrowed', unnamed=[(0, 7)]), dict(first, name='speck')]
    monkeypatch.setattr(lg_particle, 'read', lambda data, more=None: reading)
    record = lg_particles.read(one_emitter(), world=True)[0]
    mesh = {'positions': [[0, 0, 0], [1, 0, 0], [0, 1, 0]], 'uvs': [[0, 0], [1, 0], [0, 1]], 'indices': [0, 1, 2]}
    monkeypatch.setattr(lg_particles, 'read', lambda data, world=False: [dict(record, name='jet', mesh=mesh), dict(record, name='borrowed', mesh=mesh), dict(record, name='speck')])
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    jet, borrowed, speck = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    assert jet['picture'] == {'file': 'made/pictures/plain.png', 'across': 1, 'down': 1, 'frames': 1}
    from PIL import Image
    assert Image.open(world / 'effects' / jet['picture']['file']).convert('RGBA').getpixel((1, 1)) == (255, 255, 255, 255)
    assert 'picture' not in borrowed and 'picture' not in speck


def test_a_picture_the_file_takes_for_its_see_through_alone_is_white(tmp_path):
    """`combine` colour: the particle's colour, the picture's own taken as white. A grey mask drawn as a colour too made the
    fountain's plume a faint grey where Let's Go's is white."""
    from PIL import Image
    out = tmp_path / 'effects'
    (out / 'made' / 'pictures').mkdir(parents=True)
    Image.new('RGBA', (4, 4), (60, 60, 60, 60)).save(out / 'made' / 'pictures' / 'mask.png')
    Image.new('RGBA', (4, 4), (60, 60, 60, 255)).save(out / 'made' / 'pictures' / 'solid.png')
    def made(name, combine):
        e = {'combine': combine, 'picture': {'file': 'made/pictures/%s.png' % name, 'across': 1, 'down': 1, 'frames': 1}}
        made_effects.white(e, str(out))
        with Image.open(out / e['picture']['file']) as img:
            return img.convert('RGBA').getpixel((1, 1))
    assert made('mask', 'colour') == (255, 255, 255, 60)
    assert made('mask', 'add') == (60, 60, 60, 60)
    assert made('solid', 'colour') == (60, 60, 60, 255), 'a picture with no see-through of its own would be a white square'
    with Image.open(out / 'made' / 'pictures' / 'mask.png') as img:
        assert img.convert('RGBA').getpixel((1, 1)) == (60, 60, 60, 60), 'others wear it as it is'


def test_an_emitter_stands_at_its_own_place_in_its_effect():
    """The fountain's froth says 121 units up, the top of its water column; read from no place it lay as a low mound at the foot."""
    held = bytearray(one_emitter())
    struct.pack_into('<3f', held, len(held) - lg_particles.BLOCK + 0x770, 0.0, 121.0, 0.0)
    assert lg_particles.read(bytes(held), world=True)[0]['path'] == [[0, 0.0, 121.0, 0.0]]
    assert 'path' not in lg_particles.read(one_emitter(), world=True)[0]


def test_a_shifted_mist_s_cover_is_the_sheet_times_the_third_picture(tmp_path):
    """Pokemon Tower's mist: the program reads the first picture only to shift where the sheet of puffs is read, and the card's cover
    is the puffs times the third picture. The first picture was the cover, a full square, three times as dense as the game's."""
    from PIL import Image
    from moves import made
    out = tmp_path / 'effects'
    (out / 'pictures').mkdir(parents=True)
    Image.new('RGBA', (4, 4), (255, 255, 255, 255)).save(out / 'pictures' / 'shift.png')
    puffs = Image.new('RGBA', (8, 8), (0, 0, 0, 0))
    for x in range(8):
        puffs.putpixel((x, 1), (200, 200, 200, 200))
    puffs.save(out / 'pictures' / 'puffs.png')
    Image.new('RGBA', (4, 4), (102, 102, 102, 102)).save(out / 'pictures' / 'third.png')
    slots = [{'picture': 'shift', 'file': 'shift', 'slot': 0, 'cells': 1, 'wrap': ['repeat', 'repeat']},
             {'picture': 'puffs', 'file': 'puffs', 'slot': 1, 'cells': 4, 'across': 2, 'down': 2, 'frames': 4},
             {'picture': 'third', 'file': 'third', 'slot': 2, 'cells': 1, 'wrap': ['repeat', 'repeat']}]
    e = {'name': 'mist', 'draw': None, 'soft': 0.5, 'picture': {'file': 'pictures/shift.png'}}
    made_effects.grain(made, e, slots, {}, str(out), shift=True)
    with Image.open(out / e['picture']['file']) as img:
        a = img.convert('RGBA').getchannel('A')
        assert a.getpixel((2, 1)) == 80      # the puff (200) times the third picture (102 of 255)
        assert a.getpixel((2, 3)) == 0       # no puff, no cover


def test_a_world_effect_s_stripe_is_drawn_without_the_card_at_its_head(tmp_path, monkeypatch):
    """The wind of Route 17 is one thin line a streak in Let's Go; its particle's own card (a pointed oval) is the picture the stripe
    takes, and is not drawn at the head of it: they stood as white ovals on the routes round the Cycling Road (BUG-5e1a7b6e)."""
    romfs, world = tmp_path / 'romfs', tmp_path / 'world'
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a').mkdir(parents=True)
    (romfs / 'bin' / 'field' / 'effect' / 'particle' / 'a' / 'ef_a.ptcl').write_bytes(one_emitter())
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'one.json').write_text(json.dumps({'effects': [{'name': 'ef_a', 'file': 'bin/field/effect/particle/a/ef_a.ptcl'}]}))
    read = lg_particles.read

    def striped(data, **kw):
        out = read(data, **kw)
        out[0].update(trail={'life': 0.2, 'width': 1.0, 'colour': [], 'alpha': []}, trail_part='EP03')
        return out

    monkeypatch.setattr(lg_particles, 'read', striped)
    made_effects.make(str(romfs), str(world), log=lambda line: None)
    e, = json.loads((world / 'effects.json').read_text())['effects']['ef_a']['emitters']
    assert e['draw'] == 'none' and e['trail'], e


def test_a_field_emitter_of_stand_byte_1_lies_flat_on_the_water():
    """The hoops at the cave falls' feet (BUG-5e1a7bae): a reading."""
    assert made_effects.laid_on_water({'name': 'waterfall', 'unread': ['stand 1', 'x']}) == {'name': 'waterfall', 'draw': 'flat', 'unread': ['x']}
    assert made_effects.laid_on_water({'name': 'ring'}) == {'name': 'ring'}
