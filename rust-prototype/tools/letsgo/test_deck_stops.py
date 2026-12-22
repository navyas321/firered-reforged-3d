"""The importer steps the deck merge added, run to their end where the map run could stop: a map whose only deck picture is a strip (no face that looks up
may wear one), and a height file that must not be left half written."""
import json
import os

import pytest
from PIL import Image

import import_letsgo_field as field
import stand_in
import wet_rules
from test_deck import LAWN, PLANK


def test_a_pier_whose_only_picture_is_a_strip_runs_to_its_end_and_keeps_the_models_planks(tmp_path):
    w, h = 6, 6
    tiles, cells = [['W'] * w for _ in range(h)], [LAWN] * (w * h)
    for z in range(1, 4):
        tiles[z][1], cells[z * w + 1] = '.', PLANK
    m = dict(id='a', tiles=[''.join(r) for r in tiles], behaviors=[0] * (w * h), cells=cells, tilesets=['primary/general'])
    pic = str(tmp_path / 'p.png')
    Image.new('RGB', (64, 8), (90, 60, 30)).save(pic)
    stand_in.write_faces(str(tmp_path / 'a.glb'), dict(roadbrige=[[(0.5, 0.0, 0.5), (1.5, 0.0, 0.5), (1.5, 0.0, 1.5), (0.5, 0.0, 1.5)]]), dict(roadbrige=pic), dict(roadbrige=0.25))
    json.dump(dict(res=1, width=w, height=h, grid=[[0.0] * (w + 2) for _ in range(h + 2)], ponds=[], buildings=[]), open(tmp_path / 'a_height.json', 'w'))
    json.dump({'a': dict(scenes=[dict(path='letsgo/a.glb', sha256='x')])}, open(tmp_path / 'scenery.json', 'w'))
    said = []
    wet_rules.apply(str(tmp_path), 'a', m, log=said.append)
    assert not (tmp_path / 'a_deck.glb').exists()
    assert any('no deck picture' in s for s in said), said


def test_a_shared_borders_height_file_is_whole_or_as_it_was(tmp_path, monkeypatch):
    for mid in ('route1', 'pallet'):
        (tmp_path / (mid + '_height.json')).write_text(json.dumps(dict(grid=[[0.0]], res=1)))
    before = (tmp_path / 'route1_height.json').read_text()

    def breaks(fm, grid, res, fms, theirs, log=print):
        grid.append(object())      # the write fails half way
        return True
    monkeypatch.setattr(field, 'level_shared_rock', breaks)
    with pytest.raises(TypeError):
        field.released_shared_rock(str(tmp_path), dict(route1={}), log=lambda s: None)
    assert (tmp_path / 'route1_height.json').read_text() == before
