"""D-1426: a Setup that was stopped goes on from every map and room that is whole."""
import json
import os

import pytest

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
