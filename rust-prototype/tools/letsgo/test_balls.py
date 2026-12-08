"""The ball import and the game agree (0.11.0 W-2): the clip names the importer writes are the clip names the stage looks
up, and the ball keys it makes are the keys the stage chooses by ball. No Let's Go file is read: the tables are read from
the importer and from src/battle_stage.rs as text.

usage: python tools/letsgo/test_balls.py
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)


def stage_source():
    return open(os.path.join(ROOT, 'src', 'battle_stage.rs'), encoding='utf-8').read()


def test_clip_names_match_the_stage():
    import import_letsgo_balls as balls
    src = stage_source()
    m = re.search(r'pub\(super\) const BALL_CLIP_NAMES: \[&str; (\d+)\] = \[(.*?)\];', src, re.S)
    assert m, 'battle_stage.rs lists the ball clips it looks up (BALL_CLIP_NAMES)'
    names = re.findall(r'"([A-Za-z0-9]+)"', m.group(2))
    assert int(m.group(1)) == len(names)
    assert sorted(names) == sorted(balls.BALL_CLIPS), (names, list(balls.BALL_CLIPS))


def test_ball_keys_match_the_stage():
    import import_letsgo_balls as balls
    src = stage_source()
    m = re.search(r'fn ball_key\(ball: u16\) -> &\'static str \{(.*?)\n\}', src, re.S)
    assert m, 'battle_stage.rs chooses a ball model by the ball item (ball_key)'
    keys = set(re.findall(r'"(ball_[a-z]+)"', m.group(1)))
    assert keys == {'ball_' + kind for kind, _ in balls.BALLS} | {'ball_' + kind for kind, _, _ in balls.RECOLOURED}, keys
    # FireRed's item numbers (include/constants/items.h): MASTER 1, ULTRA 2, GREAT 3, POKE 4, PREMIER 12.
    for number, key in ((1, 'ball_master'), (2, 'ball_ultra'), (3, 'ball_great'), (4, 'ball_poke'), (12, 'ball_premier')):
        assert re.search(r'\b%d\s*=>\s*"%s"' % (number, key), m.group(1)) or number == 4, (number, key)


def test_the_recoloured_balls_are_the_seven_with_no_pack():
    """FireRed's items 5 to 11 (SAFARI, NET, DIVE, NEST, REPEAT, TIMER, LUXURY) each have a model made from the nearest ball's; the stage's
    ball_base says which, and the colour is a colour of the ball's own icon palette (the TIMER BALL's is the REPEAT BALL's)."""
    import import_letsgo_balls as balls
    src = stage_source()
    m = re.search(r'fn ball_key\(ball: u16\) -> &\'static str \{(.*?)\n\}', src, re.S)
    for number, kind in zip(range(5, 12), ('safari', 'net', 'dive', 'nest', 'repeat', 'timer', 'luxury')):
        assert re.search(r'\b%d\s*=>\s*"ball_%s"' % (number, kind), m.group(1)), (number, kind)
    assert [k for k, _, _ in balls.RECOLOURED] == ['safari', 'net', 'dive', 'nest', 'repeat', 'timer', 'luxury']
    base = re.search(r'fn ball_base\(key: &str\) -> &str \{(.*?)\n\}', src, re.S).group(1)
    for kind, nearest, _ in balls.RECOLOURED:
        arm = re.search(r'([^\n]*)=> "ball_%s"' % nearest, base)
        assert nearest == 'poke' or (arm and 'ball_%s"' % kind in arm.group(1)), (kind, nearest)
    pals = os.path.join(ROOT, 'reference', 'pokefirered', 'graphics', 'items', 'icon_palettes')
    if not os.path.isdir(pals):
        print('skipped the palette check: no reference/pokefirered')
        return
    palette_of = {'timer': 'repeat'}
    for kind, _, colour in balls.RECOLOURED:
        lines = open(os.path.join(pals, '%s_ball.pal' % palette_of.get(kind, kind)), encoding='utf-8').read().split('\n')[3:19]
        palette = [tuple(int(x) for x in l.split()) for l in lines if l.strip()]
        # The colour is what `main_colour` gives on the icon in its own palette.
        from PIL import Image
        icon = Image.open(os.path.join(ROOT, 'reference', 'pokefirered', 'graphics', 'items', 'icons', '%s_ball.png' % kind))
        assert balls.main_colour(list(icon.getdata()), palette) == colour, (kind, colour)


def test_recolouring_turns_the_colour_and_leaves_the_greys():
    import numpy as np
    import import_letsgo_balls as balls
    img = np.zeros((2, 4, 4), dtype=np.uint8)
    img[..., 3] = 255
    img[0, 0, :3] = (240, 200, 20)     # a yellow cap
    img[0, 1, :3] = (240, 240, 240)    # the white of the body
    img[0, 2, :3] = (20, 20, 20)       # a black band
    img[0, 3, :3] = (130, 130, 130)    # a grey
    img[1, 0, :3] = (230, 190, 30)
    out = balls.recolour_texels(img, (65, 139, 230))     # the DIVE BALL's blue
    assert (out[0, 1:, :3] == img[0, 1:, :3]).all(), 'the greys, white and black are not touched'
    assert (out[..., 3] == 255).all()
    r, g, b = [int(v) for v in out[0, 0, :3]]
    assert b > r and b > g, (r, g, b)
    assert 190 <= balls.main_hue((r, g, b))[0] * 360 <= 230, (r, g, b)


def test_recolouring_a_glb_keeps_everything_but_the_picture():
    import io
    import struct
    import numpy as np
    from PIL import Image
    import import_letsgo_balls as balls
    pic = np.zeros((4, 4, 4), dtype=np.uint8)
    pic[..., 3] = 255
    pic[..., :3] = (240, 200, 20)
    pic[3, 3, :3] = (240, 240, 240)       # a white texel: the picture has a coloured part and a grey one
    png = io.BytesIO()
    Image.fromarray(pic, 'RGBA').save(png, 'PNG')
    other = bytes(range(10))       # a view of something else, before the picture, of a length that is not a multiple of four
    blob = other + b'\x00' * (-len(other) % 4)
    doc = {'asset': {'version': '2.0'}, 'buffers': [{'byteLength': 0}],
           'bufferViews': [{'buffer': 0, 'byteOffset': 0, 'byteLength': len(other)},
                           {'buffer': 0, 'byteOffset': len(blob), 'byteLength': len(png.getvalue())}],
           'images': [{'name': 'ob0000_00_obj_col', 'mimeType': 'image/png', 'bufferView': 1}]}
    binary = blob + png.getvalue()
    doc['buffers'][0]['byteLength'] = len(binary)
    data = balls.glb_bytes(doc, binary)
    out = balls.recolour_glb(data, (65, 139, 230))
    new_doc, new_bin = balls.glb_parts(out)
    v0, v1 = new_doc['bufferViews']
    assert new_bin[v0['byteOffset']:v0['byteOffset'] + v0['byteLength']] == other
    got = np.array(Image.open(io.BytesIO(new_bin[v1['byteOffset']:v1['byteOffset'] + v1['byteLength']])).convert('RGBA'))
    assert got[0, 0, 2] > got[0, 0, 0] and struct.unpack('<I', out[8:12])[0] == len(out)


def test_every_ball_pack_is_a_thing_pack():
    import import_letsgo_balls as balls
    assert [k for k, _ in balls.BALLS][0] == 'poke', 'the POKE BALL first: its pack holds the clips every ball plays'
    assert all(p.startswith('ob0') and '_00_' in p for _, p in balls.BALLS)


def test_real_clip_lengths_match_the_director():
    """With your own Let's Go files (FIRERED_LETSGO_ROMFS): each ball clip is as many frames of 60 a second as the
    director's beat for it lasts (src/battle_director.rs)."""
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        print('skipped: FIRERED_LETSGO_ROMFS is not set')
        return
    import import_letsgo_balls as balls
    director = open(os.path.join(ROOT, 'src', 'battle_director.rs'), encoding='utf-8').read()
    one = {name: int(re.search(r'const %s: f32 = (\d+)\. / 60\.;' % const, director).group(1))
           for name, const in (('Absorb', 'ABSORB_SECS'), ('Open', 'OPEN_SECS'), ('Fall', 'FALL_SECS'), ('Click', 'CLICK_SECS'))}
    rocks = [int(x) for x in re.search(r'const ROCK_SECS: \[f32; 3\] = \[(.*?)\];', director).group(1).replace('. / 60.', '').split(',')]
    clips = balls.ball_clips(balls.pack_path(romfs, balls.BALLS[0][1]))
    for name, frames in one.items():
        assert clips[name]['frames'] == frames, (name, clips[name]['frames'], frames)
    for i, frames in enumerate(rocks):
        assert clips['Rock%d' % (i + 1)]['frames'] == frames
    assert all(c['fps'] == 60 for c in clips.values())


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)


def test_a_ball_that_cannot_be_turned_stops_the_import():
    """No coloured texel, or one saturation all over, is an error that leaves the recolour (never a picture handed back unchanged)."""
    import numpy as np
    import pytest
    import import_letsgo_balls as balls
    flat = np.full((4, 4, 4), 200, dtype=np.uint8)
    with pytest.raises(ValueError):
        balls.recolour_texels(flat, (255, 0, 0))
    with pytest.raises(ValueError):
        balls.main_colour([0, 0, 0], [(0, 0, 0)] * 16)
