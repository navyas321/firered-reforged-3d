import contextlib
import io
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
PASS_WHY = "no line of ground colour crosses the sky band"


def fail_why(last_col, row):
    """The whole reason of a ground line over columns 0..last_col that is at `row` in the last column (ground [60, 150, 60], sky [120, 170, 235])."""
    return "a line of ground colour [60, 150, 60] (sky [120, 170, 235]) crosses the sky band over columns 0-%d, at rows %d-%d in the last column" % (last_col, row, row)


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
            y = int(rows[x]) + off
            assert 0 <= y < H, "the painted line row %d of column %d is outside the picture: the test would test nothing" % (y, x)
            img[y, x] = GROUND
    return img


class SkyBand(unittest.TestCase):
    def test_the_horizon_row_of_a_level_camera_is_the_pictures_middle_row_exactly(self):
        rows = S.horizon_rows(camera(0.0), W, H)
        self.assertEqual(list(rows), [H / 2.0] * W)

    def test_the_horizon_row_of_a_camera_looking_down_by_a_pitch_is_the_pinhole_row(self):
        # A level ray is tan(pitch) above the view axis (in units of the view plane's half height); the picture row is (1 - tan(pitch) / tan(fov_y / 2)) / 2 of the height.
        pitch = 0.42
        rows = S.horizon_rows(camera(pitch), W, H)
        want = (1.0 - math.tan(pitch) / math.tan(math.radians(60.0) / 2.0)) / 2.0 * H
        # Equal to nine decimals, not bit for bit: this line and the code evaluate the same pinhole formula in a different order of floating-point operations, so the last bits differ; the row is a real number, not a pixel count.
        for r in rows:
            self.assertAlmostEqual(r, want, places=9)

    def test_a_still_with_ground_below_and_sky_above_passes(self):
        cam = camera()
        self.assertEqual(S.check_image(picture(cam), cam), (S.PASSED, PASS_WHY))

    def test_a_ground_coloured_line_across_the_sky_fails_by_name(self):
        cam = camera()
        rows = S.horizon_rows(cam, W, H)
        self.assertEqual(S.check_image(picture(cam, [(0, W - 1, -6)]), cam), (S.FAILED, fail_why(W - 1, int(rows[-1]) - 6)))

    def test_a_line_that_steps_one_row_every_twenty_columns_still_crosses(self):
        cam = camera()
        rows = S.horizon_rows(cam, W, H)
        img = picture(cam)
        for x in range(W):
            img[int(rows[x]) - 10 + (x // 20), x] = GROUND
        self.assertEqual(S.check_image(img, cam), (S.FAILED, fail_why(W - 1, int(rows[-1]) - 10 + (W - 1) // 20)))

    def test_a_ground_coloured_patch_that_does_not_cross_passes(self):
        cam = camera()
        self.assertEqual(S.check_image(picture(cam, [(10, 60, -6)]), cam), (S.PASSED, PASS_WHY))

    def test_a_line_with_a_gap_does_not_cross(self):
        cam = camera()
        self.assertEqual(S.check_image(picture(cam, [(0, 70, -6), (72, W - 1, -6)]), cam), (S.PASSED, PASS_WHY))

    def test_a_rolled_camera_judges_pixels_above_its_own_slanted_horizon(self):
        cam = camera(roll=0.08)
        rows = S.horizon_rows(cam, W, H)
        # Rolled by r about the view axis: right.y = cos(p) sin(r), up.y = cos(p) cos(r), forward.y = -sin(p); the row of column x follows from the level ray's height.
        p, r, t = 0.42, 0.08, math.tan(math.radians(60.0) / 2.0)
        def row(x):
            a = (2.0 * (x + 0.5) / W - 1.0) * t * (W / H)
            b = -(math.cos(p) * math.sin(r) * a - math.sin(p)) / (math.cos(p) * math.cos(r))
            return (1.0 - b / t) / 2.0 * H
        # Nine decimals, not bit for bit: the test writes the rolled pinhole formula in its own order of floating-point operations.
        self.assertAlmostEqual(rows[0], row(0), places=9)
        self.assertAlmostEqual(rows[-1], row(W - 1), places=9)
        self.assertNotEqual(rows[0], rows[-1], "the horizon is slanted")
        self.assertEqual(S.check_image(picture(cam), cam), (S.PASSED, PASS_WHY))
        self.assertEqual(S.check_image(picture(cam, [(0, W - 1, -2)]), cam), (S.FAILED, fail_why(W - 1, int(rows[-1]) - 2)))

    def test_no_camera_an_orthographic_camera_or_the_wrong_size_is_not_checked_never_passed(self):
        cam = camera()
        img = picture(cam)
        self.assertEqual(S.check_image(img, None), (S.NOT_CHECKED, "no camera line beside the still"))
        self.assertEqual(S.check_image(img, camera(kind="orthographic")), (S.NOT_CHECKED, "the camera is orthographic: no horizon"))
        self.assertEqual(S.check_image(img, camera(size=(80, 45))), (S.NOT_CHECKED, "the camera line is for a picture of [80, 45], the still is 160x90"))

    def test_a_camera_turned_over_is_not_checked_by_name(self):
        over = camera(pitch=2.0)
        self.assertLess(over["up"][1], 0)
        self.assertEqual(S.check_image(picture(camera()), over), (S.NOT_CHECKED, "the camera is turned over (its up points down)"))

    def test_a_picture_with_no_sky_or_no_ground_is_not_checked(self):
        steep = camera(pitch=1.2)
        self.assertEqual(S.check_image(picture(steep), steep), (S.NOT_CHECKED, "no sky in the picture (the horizon is above its top edge)"))
        level_up = camera(pitch=-1.2)
        self.assertEqual(S.check_image(np.full((H, W, 3), 9, dtype=np.uint8), level_up), (S.NOT_CHECKED, "no ground in the picture (the horizon is below its bottom edge)"))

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
            rows = S.horizon_rows(cam, W, H)
            self.assertEqual(S.check_still(ok), (S.PASSED, PASS_WHY))
            self.assertEqual(S.check_still(bad), (S.FAILED, fail_why(W - 1, int(rows[-1]) - 6)))
            self.assertEqual(S.check_still(none), (S.NOT_CHECKED, "no camera line beside the still"))
            said = io.StringIO()
            with contextlib.redirect_stdout(said):
                self.assertEqual(S.main([ok, none]), 0, "a not checked still does not fail the run, and is listed")
            self.assertEqual(said.getvalue().splitlines(), ["PASSED: %s: %s" % (ok, PASS_WHY), "NOT CHECKED: %s: no camera line beside the still" % none])
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(S.main([ok, bad, none]), 1)


if __name__ == "__main__":
    unittest.main()
