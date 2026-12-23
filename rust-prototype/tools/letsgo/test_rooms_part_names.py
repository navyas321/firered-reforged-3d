"""rooms step: the search for a room's piece read every model of every building for every room and kind (`cache` is emptied per room), to find in most of them no
part of the kind by name. The names alone are read off each file, once a process, and a model none of whose parts can be the kind is not read."""
import struct

from PIL import Image

import gfbmdl
import import_letsgo_rooms as rooms


def model_file(names):
    """A .gfbmdl of parts alone: the root table's tenth field is the vector of parts, each a table whose first field is its name."""
    out = bytearray(4)

    def table(fields, size):      # its vtable first, then the table: {field: offset in the table}
        vtable = len(out)
        n = max(fields) + 1
        out.extend(struct.pack('<HH%dH' % n, 4 + 2 * n, size, *[fields.get(i, 0) for i in range(n)]))
        at = len(out)
        out.extend(struct.pack('<i', at - vtable) + bytes(size - 4))
        return at
    root = table({9: 4}, 8)
    struct.pack_into('<I', out, 0, root)
    vector = len(out)
    out.extend(struct.pack('<I', len(names)) + bytes(4 * len(names)))
    struct.pack_into('<I', out, root + 4, vector - (root + 4))
    for k, name in enumerate(names):
        part = table({0: 4}, 8)
        struct.pack_into('<I', out, vector + 4 + 4 * k, part - (vector + 4 + 4 * k))
        text = len(out)
        out.extend(struct.pack('<I', len(name)) + name.encode() + b'\0')
        struct.pack_into('<I', out, part + 4, text - (part + 4))
    return bytes(out)


def test_a_model_with_no_part_of_the_kind_is_not_read(tmp_path, monkeypatch):
    assert gfbmdl.bone_names(model_file(['t001r01', 'bm_chair02'])) == ['t001r01', 'bm_chair02']
    folder = tmp_path / 'bin' / 'field' / 'model' / 't001r01'
    folder.mkdir(parents=True)
    (folder / 't001r0101_00.gfbmdl').write_bytes(model_file(['t001r01', 'bm_chair02']))
    reads, asked = [], gfbmdl.bone_names
    monkeypatch.setattr(gfbmdl, 'load', lambda data: reads.append('whole'))
    monkeypatch.setattr(gfbmdl, 'bone_names', lambda data: reads.append('names') or asked(data))
    romfs, key = str(tmp_path), 't001r01/t001r0101_00'
    for words, names, may in ((['statue'], [], False), (['statue', 'chair'], [], True), (['statue'], ['bm_chair02'], True)):
        assert rooms.may_hold(romfs, key, words, names) is may, (words, names)
    assert reads == ['names'], 'the names alone, and once'
    assert rooms.may_hold(romfs, 't001r01/not_there', ['statue'], []), 'a file that cannot be read this way is read whole, as before'
    src = open(rooms.__file__, encoding='utf-8').read()
    assert src.count('if not may_hold(romfs, key, words, ') == 2, "both of the search's loops over every building's models ask first"


def test_a_blended_materials_picture_is_opened_once_however_many_triangles_wear_it(tmp_path, monkeypatch):
    grey, colour = str(tmp_path / 'grey.png'), str(tmp_path / 'colour.png')
    Image.new('RGB', (8, 8), (90, 90, 90)).save(grey)
    Image.new('RGB', (8, 8), (200, 40, 40)).save(colour)
    opened, real = [], Image.open
    monkeypatch.setattr(Image, 'open', lambda p, *a, **k: opened.append(p) or real(p, *a, **k))
    assert [rooms.is_grey(p) for p in (grey, colour) * 5000] == [True, False] * 5000
    assert opened == [grey, colour]
    Image.new('RGB', (16, 16), (200, 40, 40)).save(grey)
    assert rooms.is_grey(grey) is False, 'a picture written again is read again'
    assert rooms.is_grey(str(tmp_path / 'none.png')) is False


def test_the_search_for_a_whole_flight_asks_the_names_before_it_reads():
    """The stairs search reads every other room's model too."""
    read = []

    def model(key):
        read.append(key)
        raise KeyError(key)
    model.may_hold = lambda key, words: key == 'f/has_stairs'
    assert rooms.fitting_flight('stairs up', (1, 4), ['stairs'], [('anywhere', ['f/none', 'f/has_stairs'])], model, 'south', []) is None
    assert read == ['f/has_stairs']
