"""The list of places a change touches, for a remake of those alone in a standing world folder (touched.py)."""
import json

import pytest

from world import touched


def made(tmp_path):
    (tmp_path / 'zones').mkdir()
    for name, zone in dict(silph_elevator=dict(kind='room', cells=['...']), silph_1f=dict(kind='room', source={'room': 'x'}),
                           ice_cave=dict(kind='cave', floor_kinds={'f': 'ground', 'i': 'ice'}, floor=['fi'], walls=['r ']),
                           wood=dict(kind='route', walls=['t ']), bare_table=dict(kind='cave', floor_kinds={'i': 'ice'}, floor=[' '])).items():
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(zone))
    return str(tmp_path)


def test_a_term_names_the_places_by_what_their_zone_file_says(tmp_path):
    world = made(tmp_path)
    assert touched.zones(world, ['name:*_elevator']) == ['silph_elevator']
    assert touched.zones(world, ['kind:cave']) == ['bare_table', 'ice_cave']
    assert touched.zones(world, ['floor:ice']) == ['ice_cave']      # a kind the table names but no cell wears does not count
    assert touched.zones(world, ['walls:t']) == ['wood']
    assert touched.zones(world, ['added&kind:room']) == ['silph_elevator']
    assert touched.zones(world, ['walls:t', 'name:silph_*']) == ['silph_1f', 'silph_elevator', 'wood']      # any of the terms


def test_the_list_is_what_the_launcher_takes_and_a_word_it_does_not_know_stops(tmp_path, capsys):
    world = made(tmp_path)
    assert touched.main([world, 'walls:t', 'floor:ice']) == 0 and capsys.readouterr().out == 'ice_cave,wood\n'
    assert touched.main([world, 'name:none_*']) == 0 and capsys.readouterr().out == '-\n'      # nothing: the launcher's word for no list
    with pytest.raises(ValueError):
        touched.zones(world, ['colour:red'])
