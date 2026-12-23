"""Design 3.2: the rooms' keys, and that a row overrules them."""
import os
import shutil

import room_keys

HERE = os.path.dirname(os.path.abspath(__file__))


def copy_of(tmp_path):
    copy = str(tmp_path / 'letsgo')
    shutil.copytree(HERE, copy, ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '*.pyc'))
    return copy


def edit(folder, module, line, statement):
    path = os.path.join(folder, module + '.py')
    with open(path, encoding='utf-8') as f:
        text = f.read()
    end = text.index('\n', text.index(line)) + 1
    with open(path, 'w', encoding='utf-8') as f:
        f.write(text[:end] + '    %s\n' % statement + text[end:])


def test_a_change_in_the_rooms_code_moves_every_key_and_a_change_in_the_water_moves_none(tmp_path):
    copy = copy_of(tmp_path)
    base = room_keys.global_digest(copy)
    assert base
    edit(copy, 'wet_rules', 'def apply(', '_water_changed = 1')
    edit(copy, 'import_letsgo_field', 'def write_walls(', '_walls_changed = 1')
    assert room_keys.global_digest(copy) == base, 'a change outside the rooms moved every room'
    edit(copy, 'import_letsgo_rooms', 'def raster_cover(', '_rooms_changed = 1')
    assert room_keys.global_digest(copy) != base


def test_a_room_stands_only_with_the_same_key_its_entry_and_every_file(tmp_path):
    dest = str(tmp_path)
    files_of = lambda rooms: {p for e in rooms.values() for p in e['files']}      # noqa: E731
    entries = {n: {'files': [n + '.glb']} for n in ('a', 'b', 'c', 'd')}
    for n in ('a', 'b', 'c'):      # d's file is gone
        open(os.path.join(dest, n + '.glb'), 'wb').close()
    keys = {n: room_keys.room_key('g', {'map': n}, []) for n in entries}
    room_keys.save(dest, keys)
    now = dict(keys, b=room_keys.room_key('g', {'map': 'b', 'row': 2}, []))      # b's row changed
    del entries['c']      # the game holds no entry for c
    entries['c_other'] = {'files': []}
    assert room_keys.stand(dest, {'a', 'b', 'c', 'd'}, now, entries, files_of) == {'a'}


def test_no_keys_file_keeps_nothing(tmp_path):
    assert room_keys.stand(str(tmp_path), {'a'}, {'a': 'k'}, {'a': {}}, lambda rooms: set()) == set()


def test_a_row_that_names_a_room_makes_it_again_though_its_key_stands():
    said = []
    assert room_keys.rooms_to_make({'a', 'b'}, {'a'}, said.append) == {'a', 'b'}
    assert said == ['rooms: 1 named rooms have the key they were made from; a row names them, so they are made again']
