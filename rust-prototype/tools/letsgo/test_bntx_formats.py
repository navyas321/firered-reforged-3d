"""The two-byte picture formats of the effect models, on made-up pixels (a row this short lies at the start of its block)."""
import bntx


def picture(fmt, pixels):
    return bntx.to_image({'fmt': fmt, 'w': 2, 'h': 1, 'block_h': 1, 'data': bytes(pixels).ljust(512, b'\0')})


def test_a_one_channel_picture_of_sixteen_bits_is_grey_by_its_upper_byte():
    im = picture(0x0a01, [0x34, 0x12, 0x00, 0xff])
    assert im.mode == 'L' and [im.getpixel((x, 0)) for x in (0, 1)] == [0x12, 0xff]


def test_a_two_channel_picture_keeps_its_channels_as_stored():
    im = picture(0x0901, [10, 20, 30, 40])
    assert im.mode == 'RGBA' and [im.getpixel((x, 0)) for x in (0, 1)] == [(10, 20, 0, 255), (30, 40, 0, 255)]


def written(fmt, word, pixels):
    return bntx.written({'fmt': fmt, 'w': 2, 'h': 1, 'block_h': 1, 'map': word, 'data': bytes(pixels).ljust(512, b'\0')})


def test_a_two_channel_picture_is_written_by_its_files_channel_word():
    # fxmt_3_water001_m: red, red, red, green (2, 2, 2, 3): its red is the white of the torn edge, its green the alpha.
    im = written(0x0901, (2, 2, 2, 3), [255, 20, 30, 255])
    assert [im.getpixel((x, 0)) for x in (0, 1)] == [(255, 255, 255, 20), (30, 30, 30, 255)]
    # 0 says nothing and 1 says full; a word that says the channels as they lie changes none.
    assert written(0x0901, (0, 1, 3, 2), [10, 20, 30, 40]).getpixel((0, 0)) == (0, 255, 20, 10)
    assert written(0x0901, (2, 3, 0, 1), [10, 20, 30, 40]).getpixel((0, 0)) == (10, 20, 0, 255)


def test_the_export_writes_a_two_channel_picture_by_its_word(tmp_path, monkeypatch):
    t = {'name': 'two', 'fmt': 0x0901, 'w': 2, 'h': 1, 'block_h': 1, 'map': (2, 2, 2, 3), 'data': bytes([255, 20, 30, 255]).ljust(512, b'\0')}
    monkeypatch.setattr(bntx, 'textures', lambda d: [t])
    assert bntx.export(b'', str(tmp_path)) == ['two']
    from PIL import Image
    with Image.open(tmp_path / 'two.png') as im:
        assert im.getpixel((0, 0)) == (255, 255, 255, 20)
