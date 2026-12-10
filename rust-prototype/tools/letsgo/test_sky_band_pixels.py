import json
import math
import os
import sys
import tempfile
import unittest

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sky_band_pixels as S

W, H = 160, 90
SKY, GROUND = (120, 170, 235), (60, 150, 60)


def camera(pitch=0.42, roll=0.0, kind="perspective", size=(W, H)):
    """A made camera line: looking along -z, tilted down by `pitch`, rolled by `roll` about its view axis (the shape still_camera.rs writes)."""
    fwd = np.array([0.0, -math.sin(pitch), -math.cos(pitch)])
    up = np.array([0.0, math.cos(pitch), -math.sin(pitch)])
    right = np.cross(fwd, up)
    right, up = right * math.cos(roll) + up * math.sin(roll), up * math.cos(roll) - right * math.sin(roll)
    return {"kind": kind, "eye": [5.0, 3.0, 5.0], "forward": list(fwd), "up": list(up), "right": list(right), "fov_y": math.radians(60.0),
            "aspect": size[0] / size[1], "size": list(size), "near": 0.05, "far": 1000.0}


def picture(cam, line_rows=()):
    """Sky above each column's own horizon, ground below it; `line_rows` (a list of (first column, last column, row offset from the horizon)) paints ground colour in the sky."""
    rows = S.horizon_rows(cam, W, H)
    img = np.zeros((H, W, 3), dtype=np.uint8)
    for x in range(W):
        for y in range(H):
            img[y, x] = SKY if y + 0.5 < rows[x] else GROUND
    for a, b, off in line_rows:
        for x in range(a, b + 1):
            if 0 <= int(rows[x]) + off < H:
                img[int(rows[x]) + off, x] = GROUND
    return img


class SkyBand(unittest.TestCase):
    def test_the_horizon_row_of_a_tilted_camera_is_where_a_level_ray_lands(self):
        pitch = 0.42
        rows = S.horizon_rows(camera(pitch), W, H)
        t = math.tan(math.radians(30.0))
        want = (1.0 - math.tan(pitch) / t) / 2.0 * H      # the level ray is tan(pitch)/t above the picture's middle (ny), row = (1 - ny) / 2 * H
        self.assertAlmostEqual((rows[W // 2 - 1] + rows[W // 2]) / 2, want, delta=1e-6)
        self.assertTrue(rows[0] > 0 and rows[0] < H, "a picture looking down has its horizon inside it")

    def test_a_still_with_ground_below_and_sky_above_passes(self):
        cam = camera()
        self.assertEqual(S.check_image(picture(cam), cam)[0], S.PASSED)

    def test_a_ground_coloured_line_across_the_sky_fails_by_name(self):
        cam = camera()
        status, why = S.check_image(picture(cam, [(0, W - 1, -6)]), cam)
        self.assertEqual(status, S.FAILED)
        self.assertIn("line of ground colour", why)
        self.assertIn("columns 0-%d" % (W - 1), why)

    def test_a_line_that_steps_one_row_a_column_still_crosses(self):
        cam = camera()
        rows = S.horizon_rows(cam, W, H)
        img = picture(cam)
        for x in range(W):
            img[int(rows[x]) - 10 + (x // 20), x] = GROUND
        self.assertEqual(S.check_image(img, cam)[0], S.FAILED)

    def test_a_ground_coloured_patch_that_does_not_cross_passes(self):
        cam = camera()
        self.assertEqual(S.check_image(picture(cam, [(10, 60, -6)]), cam)[0], S.PASSED)

    def test_a_line_with_a_gap_does_not_cross(self):
        cam = camera()
        self.assertEqual(S.check_image(picture(cam, [(0, 70, -6), (72, W - 1, -6)]), cam)[0], S.PASSED)

    def test_a_rolled_camera_judges_pixels_above_its_own_slanted_horizon(self):
        cam = camera(roll=0.08)
        rows = S.horizon_rows(cam, W, H)
        self.assertGreater(abs(rows[0] - rows[-1]), 2, "the horizon is slanted")
        self.assertEqual(S.check_image(picture(cam), cam)[0], S.PASSED)
        self.assertEqual(S.check_image(picture(cam, [(0, W - 1, -2)]), cam)[0], S.FAILED)

    def test_no_camera_an_orthographic_camera_or_the_wrong_size_is_not_checked_never_passed(self):
        cam = camera()
        img = picture(cam)
        self.assertEqual(S.check_image(img, None), (S.NOT_CHECKED, "no camera line beside the still"))
        self.assertEqual(S.check_image(img, camera(kind="orthographic"))[0], S.NOT_CHECKED)
        self.assertEqual(S.check_image(img, camera(size=(80, 45)))[0], S.NOT_CHECKED)

    def test_a_picture_with_no_sky_or_no_ground_is_not_checked(self):
        steep = camera(pitch=1.2)
        self.assertEqual(S.check_image(picture(steep), steep)[0], S.NOT_CHECKED, "looking steeply down: the horizon is above the top edge")
        level_up = camera(pitch=-1.2)
        self.assertEqual(S.check_image(np.full((H, W, 3), 9, dtype=np.uint8), level_up)[0], S.NOT_CHECKED)

    def test_the_command_reads_the_camera_line_beside_the_still(self):
        cam = camera()
        with tempfile.TemporaryDirectory() as d:
            ok, bad, none = (os.path.join(d, n) for n in ("ok.png", "bad.png", "none.png"))
            Image.fromarray(picture(cam)).save(ok)
            Image.fromarray(picture(cam, [(0, W - 1, -6)])).save(bad)
            Image.fromarray(picture(cam)).save(none)
            for p in (ok, bad):
                with open(S.camera_path(p), "w", encoding="utf-8") as f:
                    json.dump(cam, f)
            self.assertEqual(S.camera_path(ok), os.path.join(d, "ok.camera.json"))
            self.assertEqual(S.check_still(ok)[0], S.PASSED)
            self.assertEqual(S.check_still(bad)[0], S.FAILED)
            self.assertEqual(S.check_still(none)[0], S.NOT_CHECKED)
            self.assertEqual(S.main([ok, none]), 0, "a not checked still does not fail the run, and is listed")
            self.assertEqual(S.main([ok, bad, none]), 1)


if __name__ == "__main__":
    unittest.main()
