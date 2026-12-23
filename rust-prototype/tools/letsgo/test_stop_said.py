"""A stopped map is named the moment it is taken (13 stops stood unseen for half an hour), and the walls' and blocks' files are written whole, then put in place."""
import json
import os

import import_letsgo_field as imp
import prop_blocks
import stopped
import wall_faces


def test_a_stop_is_said_the_moment_it_is_taken(monkeypatch, capsys):
    monkeypatch.setattr(stopped, 'STOPPED', [])
    assert stopped.note(stopped.Stopped('route2', 'walls', 'PermissionError: held'))
    assert capsys.readouterr().out == 'STOPPED MAP route2: step walls: PermissionError: held\n'
    assert not stopped.note(['a line']) and capsys.readouterr().out == ''


def held_once(monkeypatch, path):
    """`path` cannot be opened to be written while something holds it; it can be replaced a moment later."""
    real, left = os.replace, [1]

    def busy(a, b):
        if str(b) == path and left[0]:
            left[0] -= 1
            raise PermissionError(13, 'held')
        return real(a, b)
    monkeypatch.setattr(os, 'replace', busy)
    opened = open

    def guarded(f, mode='r', *a, **k):
        if str(f) == path and 'w' in mode:
            raise PermissionError(13, 'held')
        return opened(f, mode, *a, **k)
    monkeypatch.setattr('builtins.open', guarded)


def test_the_walls_file_is_put_in_place_past_a_holder(tmp_path, monkeypatch):
    path = os.path.join(str(tmp_path), wall_faces.walls_name('m1'))
    monkeypatch.setattr(wall_faces, 'map_samples', lambda *a: [])
    monkeypatch.setattr(wall_faces, 'bare_cells', lambda *a: [(1, 2)])
    held_once(monkeypatch, path)
    wall_faces.write_walls(str(tmp_path), 'm1', {}, {}, None, None)
    monkeypatch.undo()
    assert json.load(open(path)) == {'cells': [[1, 2]]}
    imp.walls_without_no_cube(str(tmp_path), 'm1', [(1, 2), (3, 4)], {'no_cube': [[1, 2]]})
    assert json.load(open(path)) == {'cells': [[3, 4]]}


def test_the_rewritten_walls_and_the_blocks_files_are_put_in_place_past_a_holder(tmp_path, monkeypatch):
    path = os.path.join(str(tmp_path), wall_faces.walls_name('m1'))
    held_once(monkeypatch, path)
    imp.walls_without_no_cube(str(tmp_path), 'm1', [(1, 2), (3, 4)], {'no_cube': [[1, 2]]})
    monkeypatch.undo()
    path = os.path.join(str(tmp_path), prop_blocks.blocks_name('m1'))
    monkeypatch.setattr(prop_blocks, 'prop_blocks', lambda *a: [(1, 2, 'fountain', 0.5)])
    held_once(monkeypatch, path)
    prop_blocks.write_blocks(str(tmp_path), 'm1', {'scenes': []}, {}, log=lambda *a: None)
    monkeypatch.undo()
    assert json.load(open(path))['cells'] == [[1, 2]]
