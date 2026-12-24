"""D-1426: a Setup that was stopped goes on from every map and room that is whole."""
import json
import os

import pytest

import subprocess
import sys
import goes_on
import map_keys


def made_room(name, size=3):
    return {'name': name, 'rooms': {name: {'pieces': {'bed': {'path': f'letsgo/rooms/{name}.glb'}}}}, 'scaled': [(name, 'bed', 0.9)], 'walls': [(name, 'a', None)],
            'left': [], 'unbound': {(name, 'bed'): 0.4}, 'copies': [('x', 'y')]}


def write(dest, name, data):
    with open(os.path.join(dest, name), 'wb') as f:
        f.write(data)


def test_a_finished_room_is_taken_and_one_stopped_in_the_middle_is_not(tmp_path):
    dest = str(tmp_path)
    write(dest, 'a.glb', b'abc')
    goes_on.record(dest, 'a', made_room('a'), {'a.glb'})
    write(dest, 'b.glb', b'ab')      # stopped here: no record for b
    made, files = goes_on.read(dest, 'a')
    assert files == {'a.glb'} and made['rooms'] == made_room('a')['rooms']
    assert made['unbound'] == {('a', 'bed'): 0.4} and made['copies'] == [] and made['name'] == 'a'
    assert goes_on.read(dest, 'b') is None


@pytest.mark.parametrize('damage', [lambda p: os.remove(p), lambda p: open(p, 'wb').close()])
def test_a_room_with_a_file_gone_or_cut_short_is_made_again(tmp_path, damage):
    dest = str(tmp_path)
    write(dest, 'a.glb', b'abc')
    goes_on.record(dest, 'a', made_room('a'), {'a.glb'})
    damage(os.path.join(dest, 'a.glb'))
    assert goes_on.read(dest, 'a') is None


def test_a_room_that_names_a_file_it_does_not_hold_gets_no_record(tmp_path):
    goes_on.record(str(tmp_path), 'a', made_room('a'), {'missing.glb'})
    assert goes_on.read(str(tmp_path), 'a') is None


def test_a_record_written_half_counts_for_nothing(tmp_path):
    dest = str(tmp_path)
    os.makedirs(os.path.join(dest, goes_on.RECORDS))
    write(dest, os.path.join(goes_on.RECORDS, 'a.json'), b'{"made": {"rooms"')
    assert goes_on.read(dest, 'a') is None


def test_a_map_stopped_in_the_middle_is_made_again_and_the_finished_ones_stand():
    keys = {'one': {}, 'two': {}}
    assert goes_on.standing_maps(['one', 'two'], keys, ['two']) == ['one']      # two's key moved
    assert goes_on.standing_maps(['one'], keys, []) == ['one']      # 'three' was being made: not listed, so made
    keep = goes_on.keeps({'one'})
    assert keep(['one'], set()) and keep(['two'], set()) is None and keep(['one', 'two'], set()) is None


def test_a_stop_in_the_closing_passes_makes_their_maps_again(tmp_path):
    out = str(tmp_path)
    map_keys.save(out, {'one': {'key': 'k'}})
    map_keys.set_unpassed(out, ['one'], passing=True)
    state = map_keys.unpassed(out)
    assert state['passing']
    map_keys.forget(out, state['maps'], fragments=False)      # what keyed_plan does with a stop inside the passes
    map_keys.set_unpassed(out, [])
    assert goes_on.standing_maps(map_keys.unpassed(out)['maps'], map_keys.load(out), []) == []
    assert not goes_on.stage_done([], ['one'], map_keys.load(out), [])


def test_a_stage_that_ran_to_its_end_is_told_from_one_that_did_not():
    keys = {'one': {}, 'two': {}}
    assert goes_on.stage_done([], ['one', 'two'], keys, [])
    assert not goes_on.stage_done(['two'], ['one', 'two'], keys, [])
    assert not goes_on.stage_done([], ['one', 'two', 'three'], keys, [])
    assert not goes_on.stage_done([], ['one', 'two'], keys, ['one'])


def test_without_setups_word_nothing_is_read(monkeypatch):
    monkeypatch.delenv('FR3D_LETSGO_GOES_ON', raising=False)
    assert not goes_on.on()
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    assert goes_on.on()


def made_folder(tmp_path):
    """The scenery folder after the last map, ahead of the water, border and wall steps: two maps, keys listed as not passed, a room beside them."""
    out = tmp_path / 'letsgo'
    (out / 'rooms').mkdir(parents=True)
    (out / 'rooms' / 'bedroom.glb').write_bytes(b'room')
    for name, data in (('one_0.glb', b'one as made'), ('one_height.json', b'{"res": 1}'), ('two_0.glb', b'two as made'), ('scenery.json', b'{"one": {}, "two": {}}')):
        (out / name).write_bytes(data)
    map_keys.set_unpassed(str(out), ['one', 'two'])
    return str(out)


def files_of(out):
    return {os.path.relpath(os.path.join(d, f), out).replace('\\', '/'): open(os.path.join(d, f), 'rb').read() for d, _, names in os.walk(out) for f in names
            if goes_on.WHOLE not in os.path.relpath(d, out).split(os.sep)}


def test_what_the_other_stages_write_beside_the_steps_is_left_alone(tmp_path, monkeypatch):
    """The rooms, the arenas and the spawns write into the same folder while the steps run (import_all.run_together)."""
    import import_letsgo_field as field
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    out = made_folder(tmp_path)
    write(out, 'spawns.json', b'half')
    field.passes_over(out, None)
    write(out, 'spawns.json', b'whole spawns')
    os.makedirs(os.path.join(out, 'battle'))
    write(out, os.path.join('battle', 'cave.glb'), b'arena')
    write(out, 'one_walls.json', b'[')
    field.keyed_plan(out, 'no-romfs', [], {})
    assert open(os.path.join(out, 'spawns.json'), 'rb').read() == b'whole spawns'
    assert open(os.path.join(out, 'battle', 'cave.glb'), 'rb').read() == b'arena'
    assert not os.path.exists(os.path.join(out, 'one_walls.json'))


def half_pass(out):
    """What a water step leaves when it stops: one file edited, one half written, a new one, a list rewritten."""
    for name, data in (('one_0.glb', b'one with a bank cut in'), ('two_0.glb', b'two ha'), ('one_bed.glb', b'bed'), ('scenery.json', b'{"one": {"sea"')):
        write(out, name, data)


def test_a_stop_in_the_water_step_keeps_the_maps_as_they_were_when_the_last_one_was_whole(tmp_path, monkeypatch):
    import import_letsgo_field as field
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    out = made_folder(tmp_path)
    whole = files_of(out)
    field.passes_over(out, None)
    half_pass(out)
    assert map_keys.unpassed(out)['passing']
    assert field.keyed_plan(out, 'no-romfs', [], {}) == []
    assert files_of(out) == whole, 'the edited, half written and new files are as before the steps, the room beside them untouched'
    assert map_keys.unpassed(out) == {'maps': ['one', 'two'], 'passing': False}, 'finished maps: not made again'
    # the run that goes on runs the steps again and ends: the copy is gone
    field.passes_over(out, None)

    def no_key(*_):
        raise map_keys.Uncomputable('made-up game')
    monkeypatch.setattr(field, 'key_globals', no_key)
    field.finish_keys(out, 'no-romfs', {})
    assert not os.path.exists(os.path.join(out, goes_on.WHOLE))


@pytest.mark.parametrize('damage', ['cut', 'gone', 'no list'])
def test_a_copy_that_is_not_whole_is_not_taken_and_the_maps_are_made_again(tmp_path, monkeypatch, damage):
    import import_letsgo_field as field
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    out = made_folder(tmp_path)
    field.passes_over(out, None)
    half_pass(out)
    held = os.path.join(out, goes_on.WHOLE, 'files', 'one_0.glb')
    if damage == 'cut':
        open(held, 'wb').close()
    elif damage == 'gone':
        os.remove(held)
    else:
        os.remove(os.path.join(out, goes_on.WHOLE, 'sizes.json'))      # stopped while the copy was being made
    field.keyed_plan(out, 'no-romfs', [], {})
    assert map_keys.unpassed(out)['maps'] == [], 'part passed files: made again'
    assert open(os.path.join(out, 'two_0.glb'), 'rb').read() == b'two ha', 'nothing put back from a copy that does not agree'


def test_without_setups_word_no_copy_is_made(tmp_path, monkeypatch):
    import import_letsgo_field as field
    monkeypatch.delenv('FR3D_LETSGO_GOES_ON', raising=False)
    out = made_folder(tmp_path)
    field.passes_over(out, None)
    assert not os.path.exists(os.path.join(out, goes_on.WHOLE))


def test_a_models_record_is_the_same_kind_as_a_rooms(tmp_path):
    folder = str(tmp_path)
    os.makedirs(os.path.join(folder, 'mon'))
    write(folder, os.path.join('mon', 'a.glb'), b'abc')
    goes_on.record_model(folder, 'pm0001', {'height': 2}, ['mon/a.glb'])
    assert goes_on.read_model(folder, 'pm0001') == ({'height': 2}, {'mon/a.glb'})
    write(folder, os.path.join('mon', 'a.glb'), b'ab')
    assert goes_on.read_model(folder, 'pm0001') is None
    goes_on.record_model(folder, 'pm0002', {}, ['missing.glb'])
    assert goes_on.read_model(folder, 'pm0002') is None


def test_a_newer_setups_rows_make_their_maps_again_after_the_copy_is_put_back(tmp_path, monkeypatch):
    import import_letsgo_field as field
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    out = made_folder(tmp_path)
    field.passes_over(out, None)
    half_pass(out)
    write(out, goes_on.REMAKE, b'["two"]')
    field.keyed_plan(out, 'no-romfs', [], {})
    assert map_keys.unpassed(out) == {'maps': ['one'], 'passing': False}
    assert not os.path.exists(os.path.join(out, goes_on.REMAKE))
    write(out, goes_on.REMAKE, b'["*"]')
    field.keyed_plan(out, 'no-romfs', [], {})
    assert map_keys.unpassed(out)['maps'] == []


def test_the_world_s_maker_loads_nothing_of_the_field_maps_keys():
    """goes_on keeps the maker's records too; the field maps' keys (map_keys, and step_reach behind it) are theirs alone."""
    import map_keys
    assert (goes_on.KEYS, goes_on.UNPASSED) == (map_keys.FILE, map_keys.UNPASSED)
    here = os.path.dirname(os.path.abspath(goes_on.__file__))
    said = subprocess.run([sys.executable, '-c', 'import sys, goes_on; print(sorted({"map_keys", "step_reach"} & set(sys.modules)))'],
                          cwd=here, capture_output=True, text=True, check=True).stdout.strip()
    assert said == '[]', said
