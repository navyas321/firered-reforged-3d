"""cave-stones-grass-tops: in a model cave a lone rock cell takes the cave's own boulder, never a fill from outdoors."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

import import_letsgo_field as field  # noqa: E402


def test_a_lone_rock_cell_takes_the_caves_boulder(tmp_path, monkeypatch):
    piece = tmp_path / 'boulder.glb'
    piece.write_bytes(b'x')
    asked = []
    monkeypatch.setattr(field, 'cave_stone_piece', lambda work, size, cell, fm: asked.append((size, cell)) or str(piece))
    monkeypatch.setattr(field.glb_merge, 'merge', lambda placed, path: open(path, 'wb').write(b'glb'))
    fm = dict(id='c', tiles=['...', '.X.', '...'], cells=[0] * 9, tilesets=['primary/general', 'secondary/cave'])
    cells, scene = field.cave_stones_scene(str(tmp_path), 'c', fm, lambda x, z: 0.0, str(tmp_path), {(1, 1)})
    assert cells == {(1, 1)} and asked == [('boulder', (1, 1))] and scene['path'] == 'letsgo/c_stones.glb'
    assert field.cave_stones_scene(str(tmp_path), 'c', fm, lambda x, z: 0.0, str(tmp_path)) == (set(), None)
