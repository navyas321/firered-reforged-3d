"""LOOK-scenery-animations: the material animation decoder, the seamless rule and the sidecar, on MADE clips (a small FlatBuffer written here
in the layout the three real files were read in; the real files need the user's Let's Go files, so those tests skip without
FIRERED_LETSGO_ROMFS)."""
import json
import os
import struct
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import material_anim as ma  # noqa: E402


def build(root):
    """A FlatBuffer from nested dicts {slot: (kind, value)}: ('I', n) ('B', n) ('f', x) ('fff', (x, y, z)) inline; ('str', s) ('tab', dict)
    ('tabs', [dict]) ('vecf', [x]) ('vec3', [(x, y, z)]) ('vech', [n]) by offset (written after their table, so every offset points forward)."""
    buf = bytearray(4)

    def align(n):
        while len(buf) % n:
            buf.append(0)

    def table(spec):
        align(4)
        size = {'I': 4, 'B': 1, 'f': 4, 'fff': 12}
        fields, pos = {}, 4
        for slot in sorted(spec):
            k = spec[slot][0]
            n = size.get(k, 4)
            a = min(n, 4)
            pos = (pos + a - 1) // a * a
            fields[slot] = pos
            pos += n
        pos = (pos + 3) // 4 * 4
        nslots = max(spec) + 1 if spec else 0
        vt = len(buf)
        buf.extend(struct.pack('<HH', 4 + 2 * nslots, pos))
        for s in range(nslots):
            buf.extend(struct.pack('<H', fields.get(s, 0)))
        align(4)
        tp = len(buf)
        buf.extend(struct.pack('<i', tp - vt))
        buf.extend(bytes(pos - 4))
        refs = []
        for slot, (k, v) in spec.items():
            at = tp + fields[slot]
            if k == 'I':
                struct.pack_into('<I', buf, at, v)
            elif k == 'B':
                buf[at] = v
            elif k == 'f':
                struct.pack_into('<f', buf, at, v)
            elif k == 'fff':
                struct.pack_into('<fff', buf, at, *v)
            else:
                refs.append((at, k, v))
        for at, k, v in refs:
            align(4)
            target = len(buf)
            if k == 'str':
                b = v.encode()
                buf.extend(struct.pack('<I', len(b)) + b + b'\0')
            elif k == 'vecf':
                buf.extend(struct.pack('<I', len(v)) + struct.pack('<%df' % len(v), *v))
            elif k == 'vec3':
                buf.extend(struct.pack('<I', len(v)) + b''.join(struct.pack('<fff', *x) for x in v))
            elif k == 'vech':
                buf.extend(struct.pack('<I', len(v)) + struct.pack('<%dH' % len(v), *v))
            elif k == 'tab':
                struct.pack_into('<I', buf, at, table(v) - at)
                continue
            elif k == 'tabs':
                buf.extend(struct.pack('<I', len(v)) + bytes(4 * len(v)))
                struct.pack_into('<I', buf, at, target - at)
                for i, child in enumerate(v):
                    slot_at = target + 4 + 4 * i
                    align(4)
                    struct.pack_into('<I', buf, slot_at, table(child) - slot_at)
                continue
            struct.pack_into('<I', buf, at, target - at)
        return tp

    rp = table(root)
    struct.pack_into('<I', buf, 0, rp)
    return bytes(buf)


def track(name, kind, values, frames=None):
    t = {0: ('str', name), 1: ('B', kind)}
    if kind == 1:
        t[2] = ('tab', {0: ('fff', values) if isinstance(values, tuple) else ('f', values)})
    elif kind == 2:
        t[2] = ('tab', {0: ('vecf', values)})
    else:
        t[2] = ('tab', {0: ('vech', frames), 1: ('vec3' if values and isinstance(values[0], tuple) else 'vecf', values)})
    return t


def clip(materials, frames=100, fps=30):
    mats = [{0: ('str', n), 2: ('tabs', fl), 3: ('tabs', co)} for n, fl, co in materials]
    return build({0: ('tab', {1: ('I', frames), 2: ('I', fps)}), 2: ('tab', {0: ('tabs', mats)})})


def test_only_moving_tracks_are_kept_with_the_files_own_keys():
    d = ma.decode(clip([('sea', [track('Tex01_Translate_U', 3, [0.0, 0.5, 1.0], [0, 40, 99]), track('Tex01_Scale_U', 1, 2.0),
                                 track('Transparent', 1, 1.0)], [track('Shadow_Color', 1, (0.1, 0.2, 0.3))])]))
    assert (d['frames'], d['fps']) == (100, 30)
    assert list(d['materials']) == ['sea']
    assert d['materials']['sea'] == {'Tex01_Translate_U': {'kind': 3, 'keys': [[0, 0.0], [40, 0.5], [99, 1.0]]}}


def test_a_clip_with_nothing_moving_has_no_material():
    assert ma.decode(clip([('hull', [track('Tex01_Translate_U', 1, 0.0)], [])]))['materials'] == {}


def test_per_frame_track_keeps_every_frame():
    d = ma.decode(clip([('m', [track('Emissive_Intensity', 2, [0.5, 1.0, 0.5])], [])], frames=3))
    assert d['materials']['m']['Emissive_Intensity']['keys'] == [[0, 0.5], [1, 1.0], [2, 0.5]]


def test_seamless_when_last_equals_first_or_a_uv_translate_moves_whole_repeats():
    d = ma.decode(clip([('a', [track('Tex01_Translate_U', 3, [0.25, 3.0, 0.25], [0, 50, 99]), track('Tex02_Translate_V', 3, [0.0, 1.0], [0, 99]),
                               track('tex01_U', 3, [-3.0, 0.0], [0, 99])], [])]))
    assert ma.failing(d) == []


def test_the_wrap_is_whole_repeats_in_float32_arithmetic():
    # 0.1 and 1.1 are float32 values whose float32 difference is exactly 1.0: seamless. One float32 step more is not.
    d = ma.decode(clip([('a', [track('Tex01_Translate_U', 3, [0.1, 1.1], [0, 99])], [])]))
    assert ma.failing(d) == []
    d = ma.decode(clip([('a', [track('Tex01_Translate_U', 3, [0.1, 1.1000001], [0, 99])], [])]))
    assert ma.failing(d) == [('a', 'Tex01_Translate_U')]


def test_a_clip_that_ends_elsewhere_fails_and_is_named():
    d = ma.decode(clip([('a', [track('Tex01_Translate_V', 3, [0.0, 0.5], [0, 99]), track('Transparent', 3, [0.0, 1.0], [0, 99]),
                               track('Tex01_Translate_U', 3, [0.0, 2.0], [0, 99])], [])]))
    assert sorted(ma.failing(d)) == [('a', 'Tex01_Translate_V'), ('a', 'Transparent')]


def test_moving_tracks_the_game_does_not_play_are_listed():
    d = ma.decode(clip([('a', [track('Tex01_Rotate', 3, [0.0, 1.0, 0.0], [0, 50, 99]), track('Emissive_Intensity', 3, [0.5, 1.0, 0.5], [0, 50, 99]), track('Transparent', 3, [0.0, 1.0, 0.0], [0, 50, 99])],
                         [track('RimColor', 3, [(0.0, 0.0, 0.0), (1.0, 1.0, 1.0), (0.0, 0.0, 0.0)], [0, 50, 99])])]))
    assert ma.unplayed(d) == [('a', 'Tex01_Rotate'), ('a', 'RimColor')], 'the alpha and the emissive strength are played now (scene_anim.rs)'


def test_a_file_that_is_not_in_the_layout_is_named_and_not_decoded():
    with pytest.raises(ma.MaterialAnimError, match='frames 0'):
        ma.decode(clip([('a', [track('Tex01_Translate_U', 3, [0.0, 1.0], [0, 99])], [])], frames=0))
    with pytest.raises(ma.MaterialAnimError, match='no material table'):
        ma.decode(build({0: ('tab', {1: ('I', 5), 2: ('I', 30)})}))
    with pytest.raises(ma.MaterialAnimError, match='per-frame track has 2 values in a clip of 5 frames'):
        ma.decode(clip([('a', [track('Transparent', 2, [0.0, 1.0])], [])], frames=5))
    with pytest.raises(ma.MaterialAnimError, match='going back or past the end of the clip of 100 frames'):
        ma.decode(clip([('a', [track('Transparent', 3, [0.0, 1.0], [50, 20])], [])]))
    with pytest.raises(ma.MaterialAnimError, match='going back or past the end of the clip of 100 frames'):
        ma.decode(clip([('a', [track('Transparent', 3, [0.0, 1.0], [0, 100])], [])]))
    with pytest.raises(ma.MaterialAnimError, match='framed track has 2 frames and 3 values'):
        ma.decode(clip([('a', [track('Transparent', 3, [0.0, 1.0, 0.5], [0, 50])], [])]))
    with pytest.raises(ma.MaterialAnimError, match='framed track has 3 frames and 2 values'):
        ma.decode(clip([('a', [track('Transparent', 3, [0.0, 1.0], [0, 50, 90])], [])]))
    with pytest.raises(ma.MaterialAnimError, match='track of kind 4'):
        ma.decode(clip([('a', [track('Transparent', 4, [0.0, 1.0], [0, 99])], [])]))


def test_a_colour_track_is_decoded_in_three_floats_per_key():
    d = ma.decode(clip([('a', [], [track('lightColor', 3, [(0.0, 0.5, 1.0), (1.0, 0.5, 0.0)], [0, 99]), track('Shadow_Color', 1, (0.1, 0.2, 0.3))])]))
    assert d['materials'] == {'a': {'lightColor': {'kind': 3, 'keys': [[0, [0.0, 0.5, 1.0]], [99, [1.0, 0.5, 0.0]]]}}}
    assert ma.failing(d) == [('a', 'lightColor')]


def test_sidecar_is_written_beside_the_glb_when_the_clip_repeats_and_a_bad_clip_stops_by_name():
    log = []
    with tempfile.TemporaryDirectory() as t:
        good = os.path.join(t, 'good.gfbanm')
        open(good, 'wb').write(clip([('sea', [track('Tex01_Translate_U', 3, [0.0, 3.0], [0, 99])], [])]))
        out = ma.write_sidecar(good, os.path.join(t, 'Deck_scene.glb'), log.append)
        assert out == os.path.join(t, 'Deck_scene.anim.json')
        assert json.load(open(out)) == {'frames': 100, 'fps': 30, 'materials': {'sea': {'Tex01_Translate_U': {'kind': 3, 'keys': [[0, 0.0], [99, 3.0]]}}}}
        bad = os.path.join(t, 'bad.gfbanm')
        open(bad, 'wb').write(clip([('sea', [track('Transparent', 3, [0.0, 1.0], [0, 99])], [])]))
        try:
            ma.write_sidecar(bad, os.path.join(t, 'Other_scene.glb'), log.append)
            raise AssertionError('a clip that does not repeat must stop the import')
        except ma.MaterialAnimError as x:
            assert str(x) == "bad.gfbanm: not seamless at the wrap: [('sea', 'Transparent')]"
        assert not os.path.exists(os.path.join(t, 'Other_scene.anim.json'))
        junk = os.path.join(t, 'junk.gfbanm')
        open(junk, 'wb').write(b'\x00\x01\x02')
        try:
            ma.write_sidecar(junk, os.path.join(t, 'Junk_scene.glb'), log.append)
            raise AssertionError('a file that does not decode must stop the import')
        except ma.MaterialAnimError as x:
            assert str(x).startswith('junk.gfbanm: not decoded: ')
        assert ma.write_sidecar(os.path.join(t, 'none.gfbanm'), os.path.join(t, 'X.glb'), log.append) is None
    assert 'animation: none.gfbanm: no animation file beside the model, no sidecar' in log


def test_a_fixed_uv_translate_of_a_moving_material_is_kept_as_one_key():
    d = ma.decode(clip([('sea', [track('Tex01_Translate_U', 3, [0.0, 3.0], [0, 99]), track('Tex01_Translate_V', 1, 0.25), track('Tex02_Translate_U', 1, 0.5)], []),
                        ('still', [track('Tex01_Translate_V', 1, 0.75)], [])]))
    assert d['materials'] == {'sea': {'Tex01_Translate_V': {'kind': 3, 'keys': [[0, 0.25]]}, 'Tex01_Translate_U': {'kind': 3, 'keys': [[0, 0.0], [99, 3.0]]}}}
    assert ma.failing(d) == []


def glb_with(path, nodes, meshes, materials):
    body = json.dumps({'asset': {'version': '2.0'}, 'nodes': nodes, 'meshes': meshes, 'materials': materials}, separators=(',', ':')).encode()
    body += b' ' * (-len(body) % 4)
    open(path, 'wb').write(b'glTF' + struct.pack('<II', 2, 20 + len(body)) + struct.pack('<I', len(body)) + b'JSON' + body)


def test_a_material_no_drawn_mesh_uses_is_dropped_from_the_sidecar_and_named():
    log = []
    with tempfile.TemporaryDirectory() as t:
        anm = os.path.join(t, 'a.gfbanm')
        open(anm, 'wb').write(clip([('sea', [track('Tex01_Translate_U', 3, [0.0, 3.0], [0, 99])], []),
                                    ('juice', [track('Tex01_Translate_V', 3, [0.0, 2.0], [0, 99])], [])]))
        glb = os.path.join(t, 'Deck_scene.glb')
        # node 1 (juice) has had its mesh left out: only the sea is drawn
        glb_with(glb, [{'name': 'sea_node', 'mesh': 0}, {'name': 'juice_node'}], [{'primitives': [{'material': 0}]}, {'primitives': [{'material': 1}]}],
                 [{'name': 'sea'}, {'name': 'juice'}])
        assert ma.drawn_materials(glb) == {'sea'}
        out = ma.write_sidecar(anm, glb, log.append)
        assert ma.keep_drawn(out, glb, log.append) == out
        assert sorted(json.load(open(out))['materials']) == ['sea']
        assert 'animation: Deck_scene.anim.json: material juice is drawn by no mesh of the scene (its nodes are left out): its tracks are not kept' in log
        glb_with(glb, [{'name': 'juice_node'}], [{'primitives': [{'material': 0}]}], [{'name': 'sea'}])
        assert ma.keep_drawn(out, glb, log.append) is None and not os.path.exists(out)
        assert 'animation: Deck_scene.anim.json: no material of the clip is drawn, no sidecar' in log


def made_glb(path, material_names):
    """A glb whose JSON chunk lists the materials (the only part the piece rule reads)."""
    j = json.dumps({'asset': {'version': '2.0'}, 'materials': [{'name': n} for n in material_names]}).encode()
    j += b' ' * (-len(j) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<III', 0x46546C67, 2, 20 + len(j)) + struct.pack('<II', len(j), 0x4E4F534A) + j)
    return path


def wrote(path, materials, frames=100):
    open(path, 'wb').write(clip(materials, frames))
    return path


SCROLL = [track('Tex01_Translate_U', 3, [0.0, 3.0], [0, 99])]


def test_a_piece_holding_the_moving_material_gets_a_sidecar_with_exactly_that_track():
    log = []
    with tempfile.TemporaryDirectory() as t:
        anm = wrote(os.path.join(t, 'room.gfbanm'), [('screen', SCROLL, []), ('wall', [], []), ('lamp', [track('Tex01_Translate_V', 3, [0.0, 1.0], [0, 99])], [])])
        glb = made_glb(os.path.join(t, 'pc.glb'), ['desk', 'screen'])
        out = ma.write_piece_sidecar(glb, [(anm, {'desk', 'screen'})], log.append, 'Room PC')
        assert out == os.path.join(t, 'pc.anim.json')
        assert json.load(open(out)) == {'frames': 100, 'fps': 30, 'materials': {'screen': {'Tex01_Translate_U': {'kind': 3, 'keys': [[0, 0.0], [99, 3.0]]}}}}


def test_a_piece_without_the_moving_material_gets_none():
    with tempfile.TemporaryDirectory() as t:
        anm = wrote(os.path.join(t, 'room.gfbanm'), [('screen', SCROLL, [])])
        glb = made_glb(os.path.join(t, 'bed.glb'), ['bed', 'quilt'])
        assert ma.write_piece_sidecar(glb, [(anm, {'bed', 'quilt'})], print, 'Room bed') is None
        assert not os.path.exists(os.path.join(t, 'bed.anim.json'))
        assert ma.write_piece_sidecar(glb, [(None, {'bed'})], print, 'Room bed') is None


def test_the_source_decides_not_the_name_alone():
    # the piece has a material called 'screen', but it came from a model whose own file does not move it: the other model's track is not its
    with tempfile.TemporaryDirectory() as t:
        other = wrote(os.path.join(t, 'other.gfbanm'), [('screen', SCROLL, [])])
        own = wrote(os.path.join(t, 'own.gfbanm'), [('lamp', SCROLL, [])])
        glb = made_glb(os.path.join(t, 'p.glb'), ['screen'])
        assert ma.piece_decoded(glb, [(own, {'screen'})]) is None
        assert ma.piece_decoded(glb, [(other, set())]) is None
        assert list(ma.piece_decoded(glb, [(other, {'screen'})])['materials']) == ['screen']


def test_a_joined_piece_takes_each_models_tracks_and_a_clashing_name_gets_none_and_is_logged():
    log = []
    with tempfile.TemporaryDirectory() as t:
        a = wrote(os.path.join(t, 'a.gfbanm'), [('screen', SCROLL, []), ('same', SCROLL, [])])
        b = wrote(os.path.join(t, 'b.gfbanm'), [('panel', [track('Tex01_Translate_V', 3, [0.0, 2.0], [0, 99])], []),
                                                ('same', [track('Tex01_Translate_U', 3, [0.0, 5.0], [0, 99])], [])])
        glb = made_glb(os.path.join(t, 'joined.glb'), ['screen', 'panel', 'same'])
        d = ma.piece_decoded(glb, [(a, {'screen', 'same'}), (b, {'panel', 'same'})], log.append, 'Room joined')
        assert sorted(d['materials']) == ['panel', 'screen']
    assert any('Room joined' in x and 'same' in x and 'different tracks' in x for x in log)


def test_a_piece_whose_models_run_at_different_clocks_gets_none():
    log = []
    with tempfile.TemporaryDirectory() as t:
        a = wrote(os.path.join(t, 'a.gfbanm'), [('screen', SCROLL, [])], frames=100)
        b = wrote(os.path.join(t, 'b.gfbanm'), [('panel', SCROLL, [])], frames=200)
        glb = made_glb(os.path.join(t, 'j.glb'), ['screen', 'panel'])
        assert ma.piece_decoded(glb, [(a, {'screen'}), (b, {'panel'})], log.append, 'Room j') is None
    assert any('different clocks' in x for x in log)


def test_a_piece_clip_that_does_not_wrap_is_named_and_not_written():
    log = []
    with tempfile.TemporaryDirectory() as t:
        anm = wrote(os.path.join(t, 'room.gfbanm'), [('screen', [track('Transparent', 3, [0.0, 1.0], [0, 99])], [])])
        glb = made_glb(os.path.join(t, 'pc.glb'), ['screen'])
        assert ma.write_piece_sidecar(glb, [(anm, {'screen'})], log.append, 'Room PC') is None
    assert any('not seamless at the wrap' in x and 'Room PC' in x for x in log)


def test_a_piece_clip_with_one_track_that_does_not_wrap_keeps_the_tracks_that_do():
    # BUG-96368d14: the Trainer Tower lobby monitor's clip holds a UV scroll that wraps and a Transparent track that does not; the whole clip
    # was refused, so the monitor lost its scroll too. Each track is judged on its own: the failing one is named and left out.
    log = []
    with tempfile.TemporaryDirectory() as t:
        anm = wrote(os.path.join(t, 'room.gfbanm'), [('screen', SCROLL + [track('Transparent', 3, [0.0, 1.0], [0, 99])], [])])
        glb = made_glb(os.path.join(t, 'pc.glb'), ['screen'])
        out = ma.write_piece_sidecar(glb, [(anm, {'screen'})], log.append, 'Room PC')
        assert out == os.path.join(t, 'pc.anim.json')
        assert list(json.load(open(out))['materials']['screen']) == ['Tex01_Translate_U']
    assert any('not seamless at the wrap' in x and 'Transparent' in x and 'Room PC' in x for x in log)


def test_in_the_shared_pack_only_a_file_named_as_its_model_is_ambient_and_events_are_never_played():
    log = []
    with tempfile.TemporaryDirectory() as t:
        base = os.path.join(t, 'bin', 'field', 'model', 'anm')
        os.makedirs(base)
        open(os.path.join(base, 'warp01.gfbanm'), 'wb').write(clip([('warp01_01_add', [track('Tex01_Translate_V', 3, [0.0, 1.0], [0, 99])], [])]))
        open(os.path.join(base, 'pc_machine_l.gfbanm'), 'wb').write(clip([('machine02_com_pc', SCROLL, [])]))
        open(os.path.join(base, 'town001_door01.gfbanm'), 'wb').write(build({0: ('tab', {1: ('I', 100), 2: ('I', 30)})}))    # no material table: a bone clip
        open(os.path.join(base, 'lamp.gfbanm'), 'wb').write(clip([]))    # a material table in which nothing moves
        open(os.path.join(base, 'town001_door01.gfbanmcfg'), 'wb').write(b'x')
        ambient, event, bone_only, still = ma.pack_files(t, {'warp01', 'pc_machine', 'town001_door01', 'lamp'}, log.append)
    assert (ambient, event, bone_only, still) == (['lamp', 'town001_door01', 'warp01'], ['pc_machine_l'], ['town001_door01'], ['lamp'])
    assert any('1 event clip(s) not played' in x and '1 with no material table' in x and '1 with a material table in which nothing moves' in x
               for x in log)


def test_a_pack_file_with_a_broken_material_table_stops_with_its_name():
    with tempfile.TemporaryDirectory() as t:
        base = os.path.join(t, 'bin', 'field', 'model', 'anm')
        os.makedirs(base)
        open(os.path.join(base, 'warp01.gfbanm'), 'wb').write(clip([('warp01_01_add', [track('Tex01_Translate_U', 2, [0.0, 1.0])], [])]))
        with pytest.raises(ma.MaterialAnimError, match='shared pack: warp01.gfbanm cannot be decoded'):
            ma.pack_files(t, {'warp01'}, lambda x: None)


def test_a_piece_whose_source_file_cannot_be_decoded_or_is_missing_stops_with_the_piece_named():
    with tempfile.TemporaryDirectory() as t:
        anm = os.path.join(t, 'bad.gfbanm')
        open(anm, 'wb').write(clip([('screen', [track('Tex01_Translate_U', 2, [0.0, 1.0])], [])]))
        glb = made_glb(os.path.join(t, 'p.glb'), ['screen'])
        with pytest.raises(ma.MaterialAnimError, match='Room PC: bad.gfbanm cannot be decoded'):
            ma.piece_decoded(glb, [(anm, {'screen'})], lambda x: None, 'Room PC')
        with pytest.raises(ma.MaterialAnimError, match='Room PC: its source animation file .*gone.gfbanm is not a file'):
            ma.piece_decoded(glb, [(os.path.join(t, 'gone.gfbanm'), {'screen'})], lambda x: None, 'Room PC')
        bone = os.path.join(t, 'bone.gfbanm')
        open(bone, 'wb').write(build({0: ('tab', {1: ('I', 100), 2: ('I', 30)})}))
        assert ma.piece_decoded(glb, [(bone, {'screen'})], lambda x: None, 'Room PC') is None


def test_an_unreadable_pack_file_stops_with_its_name():
    with tempfile.TemporaryDirectory() as t:
        base = os.path.join(t, 'bin', 'field', 'model', 'anm')
        os.makedirs(os.path.join(base, 'dirlike.gfbanm'))    # opening a directory as a file fails
        with pytest.raises(ma.MaterialAnimError, match='dirlike.gfbanm cannot be read'):
            ma.pack_files(t, set(), lambda x: None)


def test_the_importer_finds_a_models_own_file_and_a_kit_models_file_only_in_the_pack_by_its_name():
    import types
    import import_letsgo_rooms as R
    with tempfile.TemporaryDirectory() as t:
        base = os.path.join(t, 'bin', 'field', 'model')
        os.makedirs(os.path.join(base, 't001r01'))
        os.makedirs(os.path.join(base, 'anm'))
        open(os.path.join(base, 't001r01', 't001r0102_00.gfbanm'), 'wb').write(b'x')
        open(os.path.join(base, 'anm', 'warp01.gfbanm'), 'wb').write(b'x')
        open(os.path.join(base, 'anm', 'pc_machine_l.gfbanm'), 'wb').write(b'x')
        mdl = lambda key: types.SimpleNamespace(key=key)
        assert R.model_anim_file(t, mdl('t001r01/t001r0102_00')) == os.path.join(base, 't001r01', 't001r0102_00.gfbanm')
        assert R.model_anim_file(t, mdl('t001r01/t001r0101_00')) is None
        assert R.model_anim_file(t, mdl('buildmodel/warp01')) == os.path.join(base, 'anm', 'warp01.gfbanm')
        assert R.model_anim_file(t, mdl('buildmodel/pc_machine')) is None    # pc_machine_l is an event clip, never a model's own file


ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


FILES = {
    't006r0306/t006r0306_00': (2401, {
        'wave_com': ['Tex01_Translate_U', 'Tex01_Translate_V', 'Tex02_Translate_U', 'Tex02_Translate_V'],
        'sea_com': ['tex01_U', 'tex01_V', 'tex02_U', 'tex02_V', 'tex03_U', 'tex03_V'],
        'cafejuice01_t006r0306_anm': ['Tex01_Translate_U', 'Tex01_Translate_V']}),
    't006pc01/t006pc01_00': (601, {'bubble01_com_pc': ['Tex01_Translate_U', 'Tex01_Translate_V']}),
    't002gym/t002gym01_00': (226, {
        'rump01_01_t002gym': ['Emissive_Intensity', 'Tex01_Translate_U', 'Tex01_Translate_V'],
        'panel_green01_02_t002gym': ['Tex01_Translate_U', 'Tex01_Translate_V'],
        'panel_blue01_02_t002gym': ['Tex01_Translate_U', 'Tex01_Translate_V'],
        'bm_comlight01_03': ['Emissive_Intensity', 'Tex01_Translate_U', 'Tex01_Translate_V'],
        'screan01_03_t002gym1': ['Tex01_Translate_U', 'Tex01_Translate_V', 'Transparent'],
        'screan01_04_t002gym': ['Tex01_Translate_U', 'Tex01_Translate_V']}),
}


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
@pytest.mark.parametrize('name', sorted(FILES))
def test_the_three_files_read_exactly_these_materials_and_tracks(name):
    """The deck, the PC room and the gym: each file's frames, and every material with every track the decoder keeps (a track that moves,
    and the fixed slot-1 translate of a material that moves, kept as one key), by name."""
    frames, tracks = FILES[name]
    d = ma.decode(open(os.path.join(ROMFS, 'bin', 'field', 'model', name + '.gfbanm'), 'rb').read())
    assert d['frames'] == frames and d['fps'] == 30
    assert {m: sorted(t) for m, t in d['materials'].items()} == tracks
    assert ma.failing(d) == []
