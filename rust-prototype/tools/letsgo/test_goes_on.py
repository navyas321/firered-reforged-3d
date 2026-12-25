"""D-1426: a Setup that was stopped goes on from every piece that is whole."""
import json
import os

import pytest

import goes_on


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


def test_a_file_of_zeros_of_the_right_size_is_not_whole(tmp_path):
    # what a power cut leaves: the file's length on the disk and none of its bytes
    dest = str(tmp_path)
    write(dest, 'a.glb', b'abc')
    goes_on.record(dest, 'a', made_room('a'), {'a.glb'})
    goes_on.record_model(dest, 'm', ['held'], {'a.glb'})
    assert goes_on.read(dest, 'a') and goes_on.read_model(dest, 'm')
    write(dest, 'a.glb', b'\0\0\0')
    assert goes_on.read(dest, 'a') is None and goes_on.read_model(dest, 'm') is None


def test_a_record_of_sizes_alone_is_not_taken(tmp_path):
    dest = str(tmp_path)
    write(dest, 'a.glb', b'abc')
    os.makedirs(os.path.join(dest, goes_on.RECORDS))
    write(dest, os.path.join(goes_on.RECORDS, 'm.json'), json.dumps({'made': [], 'sizes': {'a.glb': 3}}).encode())
    assert goes_on.read_model(dest, 'm') is None


def test_a_room_that_names_a_file_it_does_not_hold_gets_no_record(tmp_path):
    goes_on.record(str(tmp_path), 'a', made_room('a'), {'missing.glb'})
    assert goes_on.read(str(tmp_path), 'a') is None


def test_a_record_written_half_counts_for_nothing(tmp_path):
    dest = str(tmp_path)
    os.makedirs(os.path.join(dest, goes_on.RECORDS))
    write(dest, os.path.join(goes_on.RECORDS, 'a.json'), b'{"made": {"rooms"')
    assert goes_on.read(dest, 'a') is None


def test_without_setups_word_nothing_is_read(monkeypatch):
    monkeypatch.delenv('FR3D_LETSGO_GOES_ON', raising=False)
    assert not goes_on.on()
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    assert goes_on.on()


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
