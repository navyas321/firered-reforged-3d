"""The world import keeps each cell's metatile layer type and whether the metatile draws nothing (layer_marks, room-pieces-built-census):
the low four bits are FireRed's METATILE_LAYER_TYPE (0 normal, 1 covered, 2 split), 16 is added for a metatile whose 8 tile references are all
tile 0. A mark is a property of the metatile and its two tilesets, so every cell of one metatile on maps of the same tilesets has the same one.
Run from rust-prototype after the importers: python -I tools/test_layer_marks.py"""
import json
import os
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
# the game data folder's world.json (FR3D_GAME_DATA, what make_data.ps1 prints) when set, else the checked-in one
DATA = pathlib.Path(os.environ['FR3D_GAME_DATA']) if os.environ.get('FR3D_GAME_DATA') else ROOT / 'data'
world = json.loads((DATA / 'world.json').read_text(encoding='utf-8'))


def test_every_cell_has_a_mark_and_a_known_layer_type():
    for m in world['maps']:
        assert len(m['layer_marks']) == len(m['cells']), m['id']
        assert all((k & 15) in (0, 1, 2) and k < 32 for k in m['layer_marks']), m['id']
        for alt in m['alt_layouts']:
            assert len(alt['layer_marks']) == len(alt['cells']), (m['id'], alt['name'])


def test_a_mark_is_the_metatile_s_own_whatever_the_map():
    seen = {}
    for m in world['maps']:
        tilesets = tuple(m['tilesets']) if 'tilesets' in m else None
        for word, mark in zip(m['cells'], m['layer_marks']):
            key = (tilesets, word & 1023)
            assert seen.setdefault(key, mark) == mark, (m['id'], key, mark, seen[key])


def test_the_import_finds_all_three_layer_types_and_blank_metatiles():
    marks = {k for m in world['maps'] for k in m['layer_marks']}
    assert {0, 1, 2} <= {k & 15 for k in marks}, sorted(marks)
    assert any(k & 16 for k in marks) and any(not k & 16 for k in marks), sorted(marks)


if __name__ == '__main__':
    test_every_cell_has_a_mark_and_a_known_layer_type()
    test_a_mark_is_the_metatile_s_own_whatever_the_map()
    test_the_import_finds_all_three_layer_types_and_blank_metatiles()
    print('test_layer_marks: all passed')
