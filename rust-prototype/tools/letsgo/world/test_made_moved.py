"""A part of a room's own model that a place's rows move: the nodes named, by whole cells, nothing else."""
import json

import pytest

import make_zone


def _room():
    bone = lambda name, parent=-1, rot=(0, 0, 0): dict(name=name, parent=parent, trans=(100.0, 0.0, 200.0), rot=rot, scale=(1, 1, 1))
    return dict(bones=[bone('statues'), bone('floor'), bone('turned', rot=(0, 1.5, 0)), bone('under', parent=2)], groups=[], meshes=[])


def test_the_parts_a_row_names_move_by_its_cells_and_no_other():
    model = _room()
    got = make_zone.moved_parts(model, [{'part': ['statues'], 'by': [0, -1]}])
    assert [b['trans'] for b in got['bones']] == [(100.0, 0.0, 100.0)] + [(100.0, 0.0, 200.0)] * 3
    assert model['bones'][0]['trans'] == (100.0, 0.0, 200.0), 'the model given is not changed'
    assert make_zone.moved_parts(model, []) is model


@pytest.mark.parametrize('name', ['nothing', 'under'])
def test_a_part_that_is_not_there_or_hangs_under_a_turned_one_stops_the_maker_by_name(name):
    with pytest.raises(ValueError, match=name):
        make_zone.moved_parts(_room(), [{'part': [name], 'by': [0, -1]}])


def test_a_layer_s_moved_rows_are_asked_of_the_maker(tmp_path):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps({'cells': {}, 'moved': [{'part': ['statues'], 'by': [0, -1]}]}))
    assert make_zone.asked_of(str(tmp_path), 'z') == [('moved', {'part': ['statues'], 'by': [0, -1]})]
