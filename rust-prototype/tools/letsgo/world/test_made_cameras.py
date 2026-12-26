"""Let's Go's cameras of a part of a map as a zone's `cameras`, in the zone's cells."""
import struct

from world import flat, made_cameras, madeup, source


def test_a_made_up_row_s_camera_is_read_from_the_files_shape():
    holder = {0: madeup.place(1100.0, 950.0), 2: {6: madeup.F(200), 7: madeup.F(100), 8: madeup.F(160)},
              4: {1: madeup.F(912), 2: madeup.F(724)}, 5: madeup.F(0.6108652), 8: madeup.F(-0.2), 9: madeup.F(-276)}
    b = madeup.buffer({6: [{0: holder}]})
    record = flat.table(b, flat.u32(b, 0))
    row, = source.rows(b, record, 6)
    assert row['at'] == (1100.0, 0.0, 950.0) and row['camera']['half'] == (200.0, 100.0, 160.0)
    assert row['camera']['eye'] == (0.0, 912.0, 724.0) and round(row['camera']['fov']) == 35
    assert [round(v, 1) for v in row['camera']['look']] == [-0.2, -276.0]


def test_a_camera_is_written_in_the_zone_s_cells():
    camera = {'half': (200.0, 100.0, 160.0), 'eye': (0.0, 912.0, 724.0), 'look': (0.0, -276.0), 'fov': 35.0}
    row = {'at': (1100.0, 0.0, 950.0), 'yaw': 0.0, 'camera': camera}
    assert made_cameras.placed([None, {'at': (1.0, 0.0, 1.0)}, row], (-2.0, -1.0)) == [
        {'box': [11.0, 8.9, 15.0, 12.1], 'eye': [0.0, 9.12, 7.24], 'look': [0.0, -2.76], 'fov': 35.0}]
    # a box turned a quarter lies the other way round
    assert made_cameras.placed([dict(row, yaw=90.0)], (0.0, 0.0))[0]['box'] == [9.4, 7.5, 12.6, 11.5]
    assert made_cameras.placed([], (0.0, 0.0)) == []


def test_a_box_grows_over_the_walked_cells_just_past_it():
    camera = {'half': (200.0, 100.0, 200.0), 'eye': (0.0, 157.0, 449.0), 'look': (133.0, 158.0), 'fov': 35.0}
    row = {'at': (300.0, 0.0, 300.0), 'camera': camera}      # cells 1 to 5 both ways
    walked = {(x, z) for x in range(1, 6) for z in range(1, 5)}      # one column past the box's east side
    assert made_cameras.placed([row], (0.0, 0.0), walked)[0]['box'] == [1.0, 1.0, 6.0, 5.0]
    assert made_cameras.placed([row], (0.0, 0.0), set())[0]['box'] == [1.0, 1.0, 5.0, 5.0]
    # a cell another box holds moves nothing
    other = {'at': (600.0, 0.0, 300.0), 'camera': dict(camera, half=(100.0, 100.0, 200.0))}
    assert made_cameras.placed([row, other], (0.0, 0.0), walked)[0]['box'] == [1.0, 1.0, 5.0, 5.0]


def test_a_box_of_kind_2_gives_its_second_eye_and_look():
    """Viridian Forest's entrance: the box slides from its eye at the south end to a second one at the north."""
    holder = {0: madeup.place(2950.0, 6210.0), 2: {6: madeup.F(200), 7: madeup.F(200), 8: madeup.F(80)}, 4: {1: madeup.F(436), 2: madeup.F(597)},
              5: madeup.F(0.6108652), 8: madeup.F(101), 9: madeup.F(1.5), 10: madeup.U32(2), 11: {1: madeup.F(576.5), 2: madeup.F(787.7)}, 15: madeup.F(65.4)}
    b = madeup.buffer({6: [{0: holder}]})
    row, = source.rows(b, flat.table(b, flat.u32(b, 0)), 6)
    assert [round(v, 1) for v in row['camera']['north']['eye']] == [0.0, 576.5, 787.7] and [round(v, 1) for v in row['camera']['north']['look']] == [65.4, 0.0]
    assert made_cameras.placed([row], (0.0, 0.0))[0]['north'] == {'eye': [0.0, 5.765, 7.877], 'look': [0.654, 0.0]}
    holder[10] = madeup.U32(1)      # any other kind: one eye, as before
    b = madeup.buffer({6: [{0: holder}]})
    row, = source.rows(b, flat.table(b, flat.u32(b, 0)), 6)
    assert 'north' not in row['camera'] and 'north' not in made_cameras.placed([row], (0.0, 0.0))[0]
