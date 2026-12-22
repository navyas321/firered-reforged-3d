"""Read from the made room file (head1d1 and head1d2, 12-22): a seat walked on took Let's Go's whole group of sofas (21 x 6 cells for one cell), and the Mansion's
diaries stood as plain grey blocks."""
import json
import struct

import import_letsgo_rooms as rooms


def test_a_seat_is_no_whole_group_of_seats():
    one = [dict(kind='walked chair', size=[0.84, 0.84], side='south')]
    assert rooms.swallows_its_cells('walked chair', 20.98, 6.23, one)
    assert not rooms.swallows_its_cells('walked chair', 1.3, 1.1, one)
    assert not rooms.swallows_its_cells('walked sofa', 0.9, 2.9, [dict(kind='walked sofa', size=[0.84, 2.84])])
    assert not rooms.swallows_its_cells('table', 20.0, 6.0, [dict(kind='table', size=[0.92, 0.92])])      # only what one walks on


def test_a_diary_is_a_book_on_a_stand(tmp_path):
    how = rooms.made_how_for('diary')
    assert how == 'diary'
    path = str(tmp_path / 'd.glb')
    size, ys = rooms.MAKERS[how](path, 0.92, 0.92)
    with open(path, 'rb') as f:
        data = f.read()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    assert {'stand', 'cover', 'pages'} <= {m['name'] for m in j['materials']}
    assert size[0] <= 0.92 and size[2] <= 0.92 and 0.6 < ys[1] < 1.0, (size, ys)
