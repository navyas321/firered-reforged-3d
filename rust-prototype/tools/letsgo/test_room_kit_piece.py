"""BUG-94a3fac0: a room's piece of the field kit reads its pictures the right way up. The rooms importer draws the kit's Strength boulder in the
Power Plant (room-kinds.json, kind `rock`: buildmodel/kairiki_rock) through its own writer of a cut piece. Every model of the kit pack counts V
from the bottom of its pictures (BUG-ba92c067, test_kit_v_from_bottom.py); written as read, the Power Plant's boulder stood on the plain top of
its picture, a plain grey block. A room's own model counts V from the top and is written as read. The first tests use a hand-made model; the
last makes the Power Plant from your own Let's Go files (FIRERED_LETSGO_ROMFS) and is skipped without them.
usage: python -m pytest test_room_kit_piece.py
"""
import json
import os
import sys
import types

import numpy as np
import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402
import floor_check  # noqa: E402
from test_kit_v_from_bottom import COLS, MODEL, coordinates  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
PROTO = os.path.normpath(os.path.join(HERE, '..', '..'))
TRIS = [(0, (0, 1, 2), COLS, [(0.0, 0.0, 1.0)] * 3)]


def written(tmp_path, folder):
    """The two sets of coordinates of the one triangle of MODEL, cut from a model of pack `folder` and written by the rooms' piece writer."""
    out = str(tmp_path / (folder + '.glb'))
    rooms.write_piece(types.SimpleNamespace(m=MODEL, folder=folder), str(tmp_path), TRIS, out, (0.0, 0.0, 0.0))
    return coordinates(out)['rock']


def test_a_rooms_piece_of_the_field_kit_is_written_with_v_counted_from_the_top(tmp_path):
    uv0, uv1 = written(tmp_path, rooms.KIT)
    assert np.allclose(uv0, [[0.25, 0.9], [0.75, 0.9], [0.25, 0.4]], atol=1e-6), 'the fault: V was written as the kit pack counts it'
    assert np.allclose(uv1, [[0.5, 0.8], [0.5, 0.7], [0.5, 0.6]], atol=1e-6)


def test_a_rooms_piece_of_a_room_model_keeps_its_coordinates(tmp_path):
    # The Power Plant's own pack, and another room's (a piece lent from another building).
    for folder in ('r010r01', 't007r06'):
        uv0, uv1 = written(tmp_path, folder)
        assert np.allclose(uv0, [[0.25, 0.1], [0.75, 0.1], [0.25, 0.6]], atol=1e-6), folder
        assert np.allclose(uv1, [[0.5, 0.2], [0.5, 0.3], [0.5, 0.4]], atol=1e-6), folder


def test_the_kit_is_the_pack_the_kind_table_names_for_a_rooms_boulder():
    table = json.load(open(os.path.join(PROTO, 'room-kinds.json'), encoding='utf-8'))
    kit = sorted({key for kind in table['kinds'].values() for key in kind.get('kit', [])})
    assert 'buildmodel/kairiki_rock' in kit and all(key.split('/')[0] == rooms.KIT for key in kit), kit


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_the_power_plants_boulder_stands_on_its_pictures_carved_panels(tmp_path):
    from PIL import Image
    assert not rooms.ONLY, 'FR3D_ONLY_ROOMS is not set for the tests'
    row = next(r for r in json.load(open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8'))['rooms'] if r['map'] == 'PowerPlant')
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    piece = made['rooms']['PowerPlant']['pieces']['rock']
    assert piece['source'].startswith(rooms.KIT + '/kairiki_rock'), piece
    out = os.path.join(str(tmp_path / 'out'), piece['path'][len('letsgo/'):])
    # The boulder's picture is plain stone over its top third (each row one even grey) and carved panels below: every corner of the made
    # boulder stands on a panel row; written as the pack counts V, half of them stood on the plain rows.
    j, _ = floor_check.load(out)
    mat = next(m for m in j['materials'] if m['name'] == 'kairiki_rock03')
    image = j['images'][j['textures'][mat['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name']
    texdir = rooms.lent_textures(ROMFS, row['letsgo'].split('/')[0], rooms.KIT, run.work)
    grey = np.asarray(Image.open(os.path.join(texdir, image + '.png')).convert('RGB'), dtype=float).mean(axis=2)
    plain = grey.std(axis=1) < 8
    assert plain[:grey.shape[0] // 4].all() and plain[grey.shape[0] // 2:].mean() < 0.05, 'the boulder picture: plain on top, carved below'
    uv = coordinates(out)['kairiki_rock03'][0]
    rows = np.clip((uv[:, 1] * grey.shape[0]).astype(int), 0, grey.shape[0] - 1)
    assert plain[rows].mean() == 0, 'the Power Plant\'s boulder stands on its picture\'s plain stone (a plain block): %.2f' % plain[rows].mean()


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
