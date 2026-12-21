"""D-1285 (Oak's Lab, G15): the Lab's computer was the model's stair steps and railing. The Lab's `machine_base` is the platform its animated machine
stands on; its name has the word "machine" and it fits the computer's cells, and nothing looked at its materials (step01, fence01). A device is no
part that is mostly stair, fence, wall or floor materials; a released room's pin on such a part is let go. (Read once from every piece the 1.2.1
rooms shipped for a device kind: the Lab's computer was the only one.)
The first tests need no game file; the others make the Lab / read the models from your own Let's Go files (FIRERED_LETSGO_ROMFS).
usage: python -m pytest test_lab_computer.py
"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.normpath(os.path.join(HERE, '..', '..'))
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
LAB = 'PalletTown_ProfessorOaksLab'
needs_files = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")


def load(name):
    with open(os.path.join(PROTO, name), encoding='utf-8') as f:
        return json.load(f)


def test_a_part_of_stair_and_fence_materials_is_structure_and_a_machine_is_not():
    lump0 = ['fence01_t001r0301'] * 270 + ['step01_t001r03'] * 31 + ['signboard01_t001r0301'] * 28   # the Lab's machine_base#lumps0
    assert rooms.structure_materials(lump0)
    assert rooms.structure_materials(['wall01_com_pc'])
    assert not rooms.structure_materials(['step01_t001r03', 'machine06_t001r03'])
    assert not rooms.structure_materials(['pc01_t001r03'] * 270 + ['poster02_t001r0301'] * 32)   # the Lab's own pc part
    assert not rooms.structure_materials([])


def test_only_the_device_kinds_are_judged_by_their_materials():
    kinds = load('room-kinds.json')['kinds']
    devices = sorted(k for k, v in kinds.items() if v.get('device'))
    assert devices == ['PC', 'TV', 'computer', 'game console'], devices


@needs_files
def test_oaks_lab_is_made_with_a_computer_that_is_no_staircase(tmp_path):
    assert not rooms.ONLY
    row = next(r for r in load('rooms.json')['rooms'] if r['map'] == LAB)
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    piece = made['rooms'][LAB]['pieces']['computer']
    assert 'machine_base' not in piece['source'], piece['source']
    assert not piece['found'].startswith('pinned'), piece['found']
    import struct
    b = open(os.path.join(str(tmp_path / 'out'), piece['path'][len('letsgo/'):]), 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    mats = [m.get('name', '') for m in json.loads(b[20:20 + n]).get('materials', [])]
    assert not rooms.structure_materials(mats), mats
    assert piece.get('worst', 1.0) >= 0.5, piece


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
