"""BUG-18d92d0a part 6 (water-walls-order): <map>_walls.json is made from the scenes as written, and the wet rules (water_pass) edit the scenes, so the walls are
written after the water pass, over the same maps, in the one-worker path and in the several-parts path. Made-up calls, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402


def test_the_walls_are_written_after_the_water_pass_over_the_same_maps(monkeypatch):
    calls = []
    monkeypatch.setattr(imp, 'write_walls', lambda out, mids=None, log=print: calls.append(('walls', out, mids)))
    monkeypatch.setattr(imp, 'water_pass', lambda out, log=print, mids=None: calls.append(('water', out, mids)))
    imp.water_then_walls('o', ['a', 'b'], log=lambda s: None)
    assert calls == [('water', 'o', ['a', 'b']), ('walls', 'o', ['a', 'b'])], calls
    calls.clear()
    imp.water_then_walls('o', None, log=lambda s: None)
    assert calls == [('water', 'o', None), ('walls', 'o', None)], 'None is every map, for both'


def test_both_import_paths_end_with_the_one_helper_and_no_walls_before_the_water_pass():
    # main is found by its name in the file as it is now: the line numbers an imported module remembers slip when the file grows under a running suite
    import ast
    with open(imp.__file__, encoding='utf-8') as fh:
        text = fh.read()
    src = next(ast.get_source_segment(text, n) for n in ast.parse(text).body if isinstance(n, ast.FunctionDef) and n.name == 'main')
    assert src.count('water_then_walls(') == 3, 'the one-worker path, the several-parts path, and a named run with no map to make (the passes over what a stopped run left)'
    assert 'water_pass(out' not in src, 'no direct water pass in main: it runs inside water_then_walls'
    assert 'write_walls(out, made,' not in src, 'the one-worker path writes no walls of its own before the water pass'


def test_the_setup_row_names_the_seven_maps_whose_walls_change():
    # measured (fixer3-runs/ww-scan.py): wall_faces.write_walls over the made scenes of every map of the 1.1.0 install against the walls file it holds: 158 maps
    # compared, these seven differ
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'walls-are-written-after-the-water-rules.json'), encoding='utf-8'))
    assert row['areas'] == ['celadon', 'cerulean_cave_1f', 'fuchsia', 'route12', 'route17', 'route20', 'seafoam_islands_b3f'] and row['at'] == '1.2.0'
