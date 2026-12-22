"""balls-own-colours: the seven FireRed balls Let's Go has no pack for (SAFARI, NET, DIVE, NEST, REPEAT, TIMER, LUXURY) were drawn as the nearest-coloured Let's Go ball. Each is now made
from that ball's pack with FireRed's own colours on the pack's one colour picture; no two are alike. Made-up pictures, no Let's Go file.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_ball_own_colours.py"""
import os
import sys
import tempfile

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_balls  # noqa: E402
import import_letsgo_balls as balls  # noqa: E402

N = 16


def atlas(cap, neutral=(0.6, 0.6, 0.6), mark=None):
    """A made-up colour picture in the packs' layout: the cap on the left half (shaded from left to right), the rest neutral; `mark`: a coloured stripe on the cap."""
    img = np.zeros((N, N, 3), dtype=np.float32)
    for x in range(N):
        shade = 1.0 - 0.3 * x / N
        img[:, x] = np.array(cap if x < N // 2 else neutral) * (shade if x < N // 2 else 1.0)
    if mark:
        img[:, 2] = mark
    return img


PICTURES = {
    'poke': atlas((0.9, 0.2, 0.25)),
    'great': atlas((0.1, 0.5, 0.8)),
    'ultra': atlas((0.15, 0.15, 0.15), mark=(0.95, 0.8, 0.1)),
    'premier': atlas((0.85, 0.85, 0.85)),
    'master': atlas((0.5, 0.2, 0.6)),
}


def ball_places(path=None, size=(N, N)):
    """A made-up layout: the left half is the cap's dome seen from above (columns round the ball, rows from its crown down)."""
    out = np.full((size[0], size[1], 3), np.nan)
    for row in range(size[0]):
        for col in range(size[1] // 2):
            up = (row + 0.5) / size[0] * np.pi / 2
            round_ = (col + 0.5) / (size[1] // 2) * 2 * np.pi
            out[row, col] = (np.sin(up) * np.sin(round_), np.cos(up), np.sin(up) * np.cos(round_))
    return out


def look_of(kind):
    return balls.own_picture(kind, PICTURES, ball_places())


def test_1_the_seven_are_the_seven_brilliant_diamond_makes():
    assert {k: v[0] for k, v in balls.OWN_BALLS.items()} == {kind: number for number, kind in bdsp_balls.BALLS}


def test_2_each_of_the_seven_has_a_look_of_its_own_none_equal_to_another():
    looks = {k: look_of(k) for k in balls.OWN_BALLS}
    assert len(looks) == 7
    kinds = sorted(looks)
    for i, a in enumerate(kinds):
        for b in kinds[i + 1:]:
            assert not np.allclose(looks[a], looks[b], atol=0.02), (a, b)
    for k, (_, source, _, _) in balls.OWN_BALLS.items():
        assert not np.allclose(looks[k], PICTURES[source], atol=0.02), (k, 'is not its source ball')


def test_3_only_the_cap_takes_the_colour_the_rest_of_the_picture_is_the_packs_own():
    for k, (_, source, mode, target) in balls.OWN_BALLS.items():
        out = look_of(k)
        if mode == 'cap':
            assert np.array_equal(out[:, N // 2:], PICTURES[source][:, N // 2:]), k
        cap = out[:, :N // 2]
        # the cap's mean is of the target's hue: its strongest channel is the target's
        plain = balls.own_picture(k, PICTURES)[:, :N // 2]
        assert int(np.argmax(plain.mean(axis=(0, 1)))) == int(np.argmax(target)), k


def test_3b_twelve_kinds_twelve_looks():
    looks = dict({k: look_of(k) for k in balls.OWN_BALLS}, **{k: PICTURES[k] for k, _ in balls.BALLS})
    assert len(looks) == 12
    kinds = sorted(looks)
    for i, a in enumerate(kinds):
        for b in kinds[i + 1:]:
            assert not np.allclose(looks[a], looks[b], atol=0.02), (a, b)


def test_3c_each_of_the_seven_wears_marks_over_its_colour():
    for k in balls.OWN_BALLS:
        marked, plain = look_of(k), balls.own_picture(k, PICTURES)
        changed = np.any(np.abs(marked - plain) > 0.02, axis=2)
        assert changed[:, :N // 2].sum() >= 4, (k, 'no mark')
        assert not changed[:, N // 2:].any(), (k, 'a mark off the cap')
        assert changed[:, :N // 2].sum() < N * N // 2, (k, 'the marks hide the colour')


def test_4_the_caps_light_and_shade_stay():
    out = look_of('nest')[:, :N // 2]
    assert out[0, 0].sum() > out[0, N // 2 - 1].sum(), 'the cap is lighter on its lit side, as the pack drew it'


def test_5_the_import_makes_each_from_its_source_pack_with_its_own_picture():
    made = {}
    work = tempfile.mkdtemp()
    holder = os.path.join(work, 'pack.gfpak')
    open(holder, 'wb').write(b'x')

    def fake_pack_path(romfs, pack):
        return holder

    def fake_export(romfs, pack, folder):
        os.makedirs(folder, exist_ok=True)
        kind = next(k for k, p in balls.BALLS if p == pack)
        Image.fromarray((PICTURES.get(kind, PICTURES['premier']) * 255).astype(np.uint8)).save(os.path.join(folder, balls.colour_name(pack) + '.png'))
        return folder

    def fake_convert(pack, out, texdir=None, clips=None, stand=False, **kw):
        name = next(f for f in os.listdir(texdir) if f.endswith('_obj_col.png'))
        made[len(made)] = (texdir, np.asarray(Image.open(os.path.join(texdir, name))).copy())
        open(out, 'wb').write(b'glb')
        return dict(clips=9)

    saved = (balls.pack_path, balls.exported_textures, balls.char2glb.convert, balls.places)
    balls.pack_path, balls.exported_textures, balls.char2glb.convert, balls.places = fake_pack_path, fake_export, fake_convert, ball_places
    try:
        entries, failed = {}, []
        got = balls.own_balls('romfs', os.path.join(work, 'models'), entries, {}, failed)
    finally:
        balls.pack_path, balls.exported_textures, balls.char2glb.convert, balls.places = saved
    assert failed == [] and sorted(got) == sorted('ball_' + k for k in balls.OWN_BALLS)
    assert set(entries) == set(got)
    pics = [v[1] for v in made.values()][1::2]      # each ball is converted twice: plain, then with its marks
    for i in range(len(pics)):
        for j in range(i + 1, len(pics)):
            assert not np.array_equal(pics[i], pics[j]), 'two balls were made with one picture'
