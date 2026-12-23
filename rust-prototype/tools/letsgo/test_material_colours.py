"""cave-rock-five-numbers: every material a made piece writes has a colour of four numbers. The game refuses the whole file of one that has
five (a cave's rocks, boulders and things were not drawn at all). No game file is needed.
usage: python -m pytest test_material_colours.py
"""
import glob
import inspect
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import cave_marks  # noqa: E402
import gf2glb  # noqa: E402
import import_letsgo_field as field  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402
import tile_colour  # noqa: E402

THREE, FOUR = (0.55, 0.50, 0.46), (0.55, 0.50, 0.46, 1.0)


def factors(path):
    """[(material, its baseColorFactor)] of a glb."""
    data = open(path, 'rb').read()
    n = struct.unpack_from('<I', data, 12)[0]
    return [(m['name'], m['pbrMetallicRoughness']['baseColorFactor']) for m in json.loads(data[20:20 + n]).get('materials', [])
            if 'baseColorFactor' in m.get('pbrMetallicRoughness', {})]


def wrong(folder):
    return [(os.path.basename(f), name, c) for f in glob.glob(os.path.join(folder, '*.glb')) for name, c in factors(f) if len(c) != 4]


def test_a_tone_is_four_numbers_of_three_or_of_four():
    for colour in (THREE, FOUR):
        assert len(rooms.tone(colour, FOUR, 1.15)) == 4, colour


def test_the_writer_never_writes_other_than_four_numbers():
    g = gf2glb.GLB()
    for k, colour in enumerate((THREE, FOUR, FOUR + (1.0,))):
        g.material('m%d' % k, None, False, True, colour)
    assert [len(m['pbrMetallicRoughness']['baseColorFactor']) for m in g.j['materials']] == [4, 4, 4]


def test_a_caves_rocks(tmp_path, monkeypatch):
    for k, colour in enumerate((None, THREE, FOUR)):
        for size in ('boulder', 'rubble'):
            rooms.cave_rock_piece(str(tmp_path / ('%s%d.glb' % (size, k))), size, colour)
    monkeypatch.setattr(tile_colour, 'cell_rgb', lambda *a: THREE)
    fm = dict(tiles=['.'], cells=[1])
    for size in ('boulder', 'rubble', 'plate'):
        field.cave_stone_piece(str(tmp_path), size, (0, 0), fm)
    cave_marks.plate_piece(str(tmp_path / 'plate.glb'))
    assert not wrong(str(tmp_path)), wrong(str(tmp_path))


def test_every_piece_maker_of_a_room(tmp_path):
    made, not_called = 0, {}
    for name, maker in sorted(vars(rooms).items()):
        if not name.endswith('_piece') or not inspect.isfunction(maker):
            continue
        takes = list(inspect.signature(maker).parameters.values())
        if [p.name for p in takes[:3]] != ['out', 'w', 'd']:
            continue
        for k, colour in enumerate((THREE, FOUR)) if any(p.name == 'colour' for p in takes) else [(0, None)]:
            try:
                maker(str(tmp_path / ('%s%d.glb' % (name, k))), 1.0, 1.0, **({'colour': colour} if colour else {}))
                made += 1
            except Exception as error:      # a maker that needs more than a size and a colour is named below
                not_called[name] = repr(error)
    assert made >= 80 and not not_called, (made, not_called)
    assert not wrong(str(tmp_path)), wrong(str(tmp_path))


def test_every_made_line_of_a_map(tmp_path, monkeypatch):
    monkeypatch.setattr(tile_colour, 'cell_rgb', lambda *a: THREE)
    fm = dict(tiles=['...', '.X.', '...'], cells=[0] * 9, behaviors=[0] * 9, tilesets=['primary/general', 'secondary/lavender_town'],
              warps=[], signs=[], props=[], connections=[])
    for made in area_rules.MADE_LINES:
        rooms.made_fill(made, str(tmp_path / ('%s.glb' % made.replace(' ', '_'))), fm, [1, 1])
    assert not wrong(str(tmp_path)), wrong(str(tmp_path))
