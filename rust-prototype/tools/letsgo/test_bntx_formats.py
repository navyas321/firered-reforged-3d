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
